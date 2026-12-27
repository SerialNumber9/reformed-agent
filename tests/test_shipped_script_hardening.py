"""Hardening in skill and plugin scripts that ship with the repository.

Each module is loaded from its file. The host modules a plugin imports at the
top (``hermes_cli``, ``hermes_constants``, the Honcho client) are not part of
this repository, so the tests put minimal stand-ins in ``sys.modules``.

Runs with the standard library alone: ``python3 -m unittest
tests/test_shipped_script_hardening.py``.
"""

from __future__ import annotations

import importlib.util
import json
import os
import re
import shutil
import ssl
import subprocess
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]


def _stub_modules(stubs: dict[str, dict[str, object]] | None) -> dict[str, types.ModuleType]:
    modules = {}
    for name, attributes in (stubs or {}).items():
        module = types.ModuleType(name)
        for key, value in attributes.items():
            setattr(module, key, value)
        modules[name] = module
    return modules


def _load(relative: str, stubs: dict[str, dict[str, object]] | None = None) -> types.ModuleType:
    modules = _stub_modules(stubs)
    path = ROOT / relative
    spec = importlib.util.spec_from_file_location(f"hardening_{path.stem}", path)
    module = importlib.util.module_from_spec(spec)
    # Dataclasses look their module up in sys.modules while the class is built.
    modules[spec.name] = module
    with mock.patch.dict(sys.modules, modules):
        spec.loader.exec_module(module)
    return module


class DomainIntelTlsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.module = _load("optional-skills/research/domain-intel/scripts/domain_intel.py")

    def test_verified_context_refuses_protocols_older_than_tls_1_2(self) -> None:
        ctx = self.module.tls_context()
        self.assertEqual(ctx.minimum_version, ssl.TLSVersion.TLSv1_2)
        self.assertEqual(ctx.verify_mode, ssl.CERT_REQUIRED)
        self.assertTrue(ctx.check_hostname)

    def test_unverified_context_still_refuses_old_protocols(self) -> None:
        ctx = self.module.tls_context(verify=False)
        self.assertEqual(ctx.minimum_version, ssl.TLSVersion.TLSv1_2)
        self.assertEqual(ctx.verify_mode, ssl.CERT_NONE)
        self.assertFalse(ctx.check_hostname)

    def test_check_ssl_takes_both_contexts_from_the_helper(self) -> None:
        wrapped = mock.MagicMock()
        wrapped.__enter__.return_value.getpeercert.return_value = {}
        wrapped.__enter__.return_value.cipher.return_value = ("TLS_AES_128_GCM_SHA256", "TLSv1.3", 128)
        contexts = [mock.MagicMock(), mock.MagicMock()]
        contexts[0].wrap_socket.side_effect = ssl.SSLCertVerificationError("expired")
        contexts[1].wrap_socket.return_value = wrapped
        with mock.patch.object(self.module, "tls_context", side_effect=contexts) as helper, mock.patch.object(
            self.module.socket, "create_connection", return_value=mock.MagicMock()
        ):
            result = self.module.check_ssl("example.test")
        self.assertEqual(helper.call_args_list, [mock.call(), mock.call(verify=False)])
        self.assertIn("expired", result["verification_warning"])

    def test_check_available_takes_its_context_from_the_helper(self) -> None:
        context = mock.MagicMock()
        with (
            mock.patch.object(self.module, "tls_context", return_value=context) as helper,
            mock.patch.object(self.module.socket, "getaddrinfo", side_effect=OSError),
            mock.patch.object(self.module.socket, "create_connection", return_value=mock.MagicMock()),
            mock.patch.object(self.module.urllib.request, "urlopen", side_effect=OSError),
        ):
            result = self.module.check_available("example.invalid-tld")
        helper.assert_called_once_with(verify=False)
        context.wrap_socket.assert_called_once()
        self.assertTrue(result["signals"]["ssl_reachable"])


class OpenClawHostTests(unittest.TestCase):
    def setUp(self) -> None:
        self.module = _load("optional-skills/migration/openclaw-migration/scripts/openclaw_to_hermes.py")

    def test_host_comes_from_the_url_authority(self) -> None:
        url_host = self.module.url_host
        self.assertEqual(url_host("https://API.OpenAI.com/v1"), "api.openai.com")
        self.assertEqual(url_host("api.openai.com/v1"), "api.openai.com")
        self.assertEqual(url_host("https://openai.com.proxy.example/v1"), "openai.com.proxy.example")
        self.assertEqual(url_host("https://proxy.example/openai.com"), "proxy.example")
        self.assertEqual(url_host("http://[::1"), "")
        self.assertEqual(url_host("//api.openai.com/v1"), "api.openai.com")
        self.assertEqual(url_host("https://someone@API.openai.com:8443/v1"), "api.openai.com")

    def _provider_env_vars(self, base_url: str) -> list[str]:
        import tempfile

        added: list[str] = []
        with tempfile.TemporaryDirectory() as source, tempfile.TemporaryDirectory() as target:
            migrator = self.module.Migrator(
                source_root=Path(source),
                target_root=Path(target),
                execute=False,
                workspace_target=None,
                overwrite=False,
                migrate_secrets=True,
                output_dir=None,
            )
            migrator.merge_env_values = lambda values, *_args, **_kwargs: added.extend(values)
            migrator.migrate_provider_keys(
                {"models": {"providers": {"custom": {"apiKey": "placeholder", "baseUrl": base_url}}}}
            )
        return added

    def test_provider_key_mapping_reads_the_host(self) -> None:
        self.assertEqual(self._provider_env_vars("https://api.openai.com/v1"), ["OPENAI_API_KEY"])
        self.assertEqual(self._provider_env_vars("//api.openai.com/v1"), ["OPENAI_API_KEY"])
        self.assertEqual(self._provider_env_vars("https://openai.com.proxy.example/v1"), [])
        self.assertEqual(self._provider_env_vars("https://proxy.example/openai.com/v1"), [])


class SpotifyIdTests(unittest.TestCase):
    def setUp(self) -> None:
        self.module = _load(
            "plugins/spotify/client.py",
            {
                "httpx": {},
                "hermes_cli": {},
                "hermes_cli.auth": {"AuthError": RuntimeError, "resolve_spotify_runtime_credentials": None},
            },
        )

    def test_open_spotify_links_give_their_id(self) -> None:
        normalize = self.module.normalize_spotify_id
        self.assertEqual(normalize("https://open.spotify.com/track/abc123?si=x"), "abc123")
        self.assertEqual(normalize("open.spotify.com/playlist/p1", "playlist"), "p1")
        self.assertEqual(normalize("//open.spotify.com/track/abc123"), "abc123")
        self.assertEqual(normalize("https://OPEN.spotify.com:443/track/abc123"), "abc123")
        with self.assertRaises(self.module.SpotifyError):
            normalize("https://open.spotify.com/album/a1", "track")

    def test_other_hosts_are_not_read_as_spotify_links(self) -> None:
        normalize = self.module.normalize_spotify_id
        url = "https://evil.example/open.spotify.com/track/abc123"
        self.assertEqual(normalize(url), url)


class AchievementsImportFailureTests(unittest.TestCase):
    def test_response_names_the_failure_and_the_log_keeps_the_reason(self) -> None:
        module = _load("plugins/hermes-achievements/dashboard/plugin_api.py")
        with mock.patch.dict(sys.modules, {"hermes_state": None}), self.assertLogs(level="WARNING") as logs:
            result = module.scan_sessions()
        self.assertEqual(result["error"], "Could not import SessionDB")
        self.assertEqual(result["scan_meta"]["mode"], "failed")
        self.assertIn("hermes_state", "\n".join(logs.output))

    def test_scan_status_keeps_the_failure_text_in_the_log(self) -> None:
        module = _load("plugins/hermes-achievements/dashboard/plugin_api.py")
        failure = RuntimeError("cannot open /home/someone/.hermes/state.db")
        with mock.patch.object(module, "compute_all", side_effect=failure), self.assertLogs(level="ERROR") as logs:
            module._run_scan_and_update_cache(False)
        status = module._scan_status_payload()
        self.assertEqual(status["state"], "failed")
        self.assertNotIn("state.db", str(status["last_error"]))
        self.assertIn("state.db", "\n".join(logs.output))


KEY = "hc-0123456789abcdef-tail"


class HonchoKeyStateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.module = _load(
            "plugins/memory/honcho/cli.py",
            {
                "hermes_constants": {"get_hermes_home": lambda: Path(".")},
                "plugins": {},
                "plugins.memory": {},
                "plugins.memory.honcho": {},
                "plugins.memory.honcho.client": {
                    "resolve_active_host": None,
                    "resolve_config_path": None,
                    "HOST": "hermes",
                },
                "hermes_cli": {},
                "hermes_cli.config": {"cfg_get": None},
            },
        )

    def test_key_state_shows_no_part_of_the_key(self) -> None:
        self.assertEqual(self.module.key_state(KEY), "set")
        self.assertEqual(self.module.key_state(""), "not set")

    def test_status_shows_no_part_of_the_key(self) -> None:
        import contextlib
        import io

        config = mock.MagicMock(api_key=KEY, enabled=False, raw={}, host="hermes")
        client = types.ModuleType("plugins.memory.honcho.client")
        client.HonchoClientConfig = mock.MagicMock(**{"from_global_config.return_value": config})
        client.get_honcho_client = None
        out = io.StringIO()
        with (
            mock.patch.dict(sys.modules, {"honcho": types.ModuleType("honcho"), client.__name__: client}),
            mock.patch.multiple(
                self.module,
                _read_config=lambda: {"apiKey": KEY},
                _config_path=lambda: Path("honcho.json"),
                _local_config_path=lambda: Path("honcho.json"),
                _active_profile_name=lambda: "default",
                _host_key=lambda: "hermes",
            ),
            contextlib.redirect_stdout(out),
        ):
            self.module.cmd_status(types.SimpleNamespace(all=False))
        self.assertIn("API key:        set", out.getvalue())
        self.assertNotIn(KEY[-4:], out.getvalue())
        self.assertNotIn(KEY[:6], out.getvalue())

    def _output_until_first_prompt(self, command, **patches) -> str:
        import contextlib
        import io

        def prompt(label, *_args, **_kwargs):
            if label == "Cloud or local?":
                return "cloud"
            raise StopAtPrompt

        out = io.StringIO()
        with (
            mock.patch.multiple(self.module, _read_config=lambda: {"apiKey": KEY}, _prompt=prompt, **patches),
            contextlib.redirect_stdout(out),
            self.assertRaises(StopAtPrompt),
        ):
            command(types.SimpleNamespace())
        return out.getvalue()

    def test_setup_shows_no_part_of_the_key(self) -> None:
        output = self._output_until_first_prompt(
            self.module.cmd_setup,
            _ensure_sdk_installed=lambda: True,
            _config_path=lambda: Path("honcho.json"),
            _local_config_path=lambda: Path("honcho.json"),
            _host_key=lambda: "hermes",
        )
        self.assertIn("Current API key: set", output)
        self.assertNotIn(KEY[-4:], output)

    def test_migrate_shows_no_part_of_the_key(self) -> None:
        output = self._output_until_first_prompt(self.module.cmd_migrate, _resolve_api_key=lambda _cfg: KEY)
        self.assertIn("Honcho API key already configured.", output)
        self.assertNotIn(KEY[-4:], output)


class ParrotTemplateTests(unittest.TestCase):
    def setUp(self):
        class Upstream:
            def __init__(self, **fields):
                self.__dict__.update(fields)

            def __class_getitem__(cls, _parameters):
                return cls

        self.parrot = _load("optional-skills/research/darwinian-evolver/scripts/parrot_openrouter.py", {
            "openai": {"OpenAI": object},
            "darwinian_evolver.cli_common": dict.fromkeys((
                "build_hyperparameter_config_from_args", "register_hyperparameter_args", "parse_learning_log_view_type",
            )),
            "darwinian_evolver.evolve_problem_loop": {"EvolveProblemLoop": None},
            "darwinian_evolver.learning_log": {"LearningLogEntry": None},
            "darwinian_evolver.problem": dict.fromkeys((
                "EvaluationFailureCase", "EvaluationResult", "Evaluator", "Mutator", "Organism", "Problem",
            ), Upstream),
        })
        self.parrot._prompt_llm = self.llm = mock.Mock(side_effect=lambda prompt: prompt)

    def test_only_the_phrase_placeholder_is_replaced(self):
        code = "{{ 7 * 7 }} {{ phrase.__class__ }} {% for x in phrase %}x{% endfor %}"
        phrase = r"a\1 {{ phrase }}"
        organism = self.parrot.ParrotOrganism(prompt_template="{{ phrase }}|{{phrase}}|" + code)
        self.assertEqual(organism.run(phrase), f"{phrase}|{phrase}|{code}")

    def test_an_empty_prompt_is_not_sent(self):
        self.assertEqual(self.parrot.ParrotOrganism(prompt_template="").run("bla"), "")
        self.llm.assert_not_called()

    def test_mutation_passes_model_text_on_as_written(self):
        organism = self.parrot.ParrotOrganism(prompt_template="Say {{ phrase }} {{ 7 * 7 }}")
        failure = self.parrot.ParrotEvaluationFailureCase(phrase="{{ 1 + 1 }}", response="{% raw %}")
        self.llm.side_effect = ["Try this:\n```\n{{ 6 * 7 }} {{ phrase }}\n```\n", "no template"]
        mutate = self.parrot.ImproveParrotMutator().mutate
        self.assertEqual([new.prompt_template for new in mutate(organism, [failure], [])], ["{{ 6 * 7 }} {{ phrase }}"])
        for text in (organism.prompt_template, failure.phrase, failure.response):
            self.assertIn(f"\n```\n{text}\n```\n", self.llm.call_args.args[0])
        self.assertEqual(mutate(organism, [failure], []), [])


class SkillEnvFileTests(unittest.TestCase):
    """A skill page must not tell the agent to load every stored key into a command."""

    WHOLE_FILE = re.compile(
        r"""\bload_dotenv\s*\(
        |(?:^|[\s;&|`(])(?:source|\.)\s+\S*(?:\.hermes|HERMES_HOME)\S*/\.env\b
        |\bcat\s+\S*(?:\.hermes|HERMES_HOME)\S*/\.env\b[^\n]*\bxargs\b""",
        re.MULTILINE | re.VERBOSE,
    )

    def test_pattern_finds_each_way_to_load_the_file(self):
        for text in (
            'load_dotenv(os.path.expanduser("~/.hermes/.env"))',
            "set -a; source ~/.hermes/.env",
            '. "${HERMES_HOME:-$HOME/.hermes}/.env"',
            "export $(cat ~/.hermes/.env | xargs)",
        ):
            with self.subTest(text=text):
                self.assertRegex(text, self.WHOLE_FILE)
        self.assertNotRegex("Store the token in the home. ~/.hermes/.env holds it.", self.WHOLE_FILE)

    def test_no_skill_page_loads_the_whole_file(self):
        folders = ("skills", "optional-skills", "website/docs/user-guide/skills")
        pages = [page for folder in folders for page in (ROOT / folder).rglob("*.md")]
        self.assertTrue(pages)
        found = [str(page.relative_to(ROOT)) for page in pages
                 if self.WHOLE_FILE.search(page.read_text(encoding="utf-8"))]
        self.assertEqual(found, [])


# Stands in for PyYAML: JSON is enough here, and like PyYAML the error quotes the text.
FAKE_YAML = """
import json

class YAMLError(Exception):
    pass

def safe_load(text):
    try:
        return json.loads(text) if text.strip() else None
    except ValueError:
        raise YAMLError("could not read: " + text) from None

def dump(data, **_options):
    return json.dumps(data)
"""


@unittest.skipIf(os.name == "nt" or shutil.which("bash") is None, "the scripts run under bash on Linux and macOS")
class SkillShellScriptTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.tmp = Path(directory.name)
        self.bin = self.tmp / "bin"
        # A quote and a space in the path must not reach the Python code or split an argument.
        self.home = self.tmp / "it's a home"
        for folder in (self.bin, self.home):
            folder.mkdir()
        self.config = self.home / "config.yaml"

    def stub(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\n{body}\n", encoding="utf-8")
        path.chmod(0o755)

    def run_script(self, relative, *args, path=os.environ["PATH"]):
        env = {
            "HOME": str(self.home), "HERMES_HOME": str(self.home), "PYTHONPATH": str(self.tmp),
            "PATH": f"{self.bin}{os.pathsep}{path}",
        }
        return subprocess.run(
            [shutil.which("bash"), str(ROOT / relative), *args], cwd=self.tmp, env=env,
            capture_output=True, encoding="utf-8", timeout=60, check=False,
        )

    def set_up_touchdesigner(self):
        (self.tmp / "yaml.py").write_text(FAKE_YAML, encoding="utf-8")
        for tool in ("curl", "nc", "pgrep"):
            self.stub(tool, "exit 1")
        result = self.run_script("skills/creative/touchdesigner-mcp/scripts/setup.sh")
        return result.stdout + result.stderr

    def test_touchdesigner_entry_keeps_the_other_settings_and_a_backup(self):
        for original, kept in (
            (b'{"model": "example", "mcp_servers": {"other": {}}}', {"model": "example", "mcp_servers": {"other": {}}}),
            (b'{"mcp_servers": null}', {"mcp_servers": {}}),
            (b"", {"mcp_servers": {}}),
        ):
            with self.subTest(original=original):
                self.config.write_bytes(original)
                self.config.chmod(0o644)
                output = self.set_up_touchdesigner()
                self.assertIn("entry added to config", output)
                self.assertIn("Restart Hermes session", output)
                kept["mcp_servers"]["twozero_td"] = {
                    "url": "http://localhost:40404/mcp", "timeout": 120, "connect_timeout": 60,
                }
                self.assertEqual(json.loads(self.config.read_bytes()), kept)
                backup = self.home / "config.yaml.bak"
                self.assertEqual(backup.read_bytes(), original)
                self.assertEqual(set(self.home.iterdir()), {self.config, backup})
                for path in (self.config, backup):
                    self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_touchdesigner_setup_writes_through_a_linked_config(self):
        target = self.tmp / "shared.yaml"
        target.write_bytes(b"{}")
        self.config.symlink_to(target)
        self.assertIn("entry added to config", self.set_up_touchdesigner())
        self.assertTrue(self.config.is_symlink())
        self.assertIn("twozero_td", json.loads(target.read_bytes())["mcp_servers"])

    def test_touchdesigner_setup_leaves_unusable_settings_alone_and_unquoted(self):
        for contents in (
            f'{{"api_key": "{KEY}"'.encode(), f'["{KEY}"]'.encode(),
            f'{{"mcp_servers": ["{KEY}"]}}'.encode(), KEY.encode() + b"\xff",
        ):
            with self.subTest(contents=contents):
                self.config.write_bytes(contents)
                output = self.set_up_touchdesigner()
                self.assertIn("Could not update config", output)
                self.assertIn("manually", output)
                self.assertNotIn("Restart Hermes session", output)
                self.assertNotIn(KEY, output)
                self.assertEqual(self.config.read_bytes(), contents)
                self.assertEqual(list(self.home.iterdir()), [self.config])

    def test_touchdesigner_setup_cleans_up_when_a_write_fails(self):
        contents = json.dumps({"api_key": KEY}).encode()
        self.config.write_bytes(contents)
        backup = self.home / "config.yaml.bak"
        backup.mkdir()
        output = self.set_up_touchdesigner()
        self.assertIn("Could not update config", output)
        self.assertNotIn(KEY, output)
        self.assertEqual(self.config.read_bytes(), contents)
        self.assertEqual(set(self.home.iterdir()), {self.config, backup})

    def test_p5js_server_listens_on_loopback_in_the_chosen_folder(self):
        self.stub("python3", 'printf "%s\\n" "${PWD##*/}" "$@"')
        script = "skills/creative/p5js/scripts/serve.sh"
        for port in ("1", "65535"):
            with self.subTest(port=port):
                result = self.run_script(script, port, str(self.home))
                self.assertEqual(result.returncode, 0)
                self.assertEqual(result.stdout.splitlines()[-6:],
                                 [self.home.name, "-m", "http.server", port, "--bind", "127.0.0.1"])
        self.assertIn("http://127.0.0.1:8080\n", self.run_script(script).stdout)

    def test_p5js_server_does_not_start_with_a_bad_port_or_folder(self):
        for tool in ("npx", "python3"):
            self.stub(tool, "echo started")
        script = "skills/creative/p5js/scripts/serve.sh"
        for port in ("0", "080", "65536", "123456", "80a", "-1", "80 --bind 0.0.0.0"):
            with self.subTest(port=port):
                result = self.run_script(script, port)
                self.assertEqual((result.returncode, result.stdout), (1, ""))
                self.assertIn("invalid port", result.stderr)
        result = self.run_script(script, "8080", str(self.tmp / "missing"))
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertIn("directory not accessible", result.stderr)

    def test_p5js_server_uses_node_without_python_and_stops_without_either(self):
        script = "skills/creative/p5js/scripts/serve.sh"
        only_stubs = str(self.bin)
        result = self.run_script(script, path=only_stubs)
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertIn("need python3 or npx", result.stderr)
        self.stub("npx", 'printf "%s\\n" "${PWD##*/}" "$@"')
        result = self.run_script(script, "3000", str(self.home), path=only_stubs)
        self.assertEqual(result.stdout.splitlines()[-4:],
                         [self.home.name, "serve", "--listen", "tcp://127.0.0.1:3000"])


class StopAtPrompt(Exception):
    pass


if __name__ == "__main__":
    unittest.main()
