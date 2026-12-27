"""Checks the .vsix as VS Code and its store read it. Run vscode/pack.py first."""

import json
import re
import unittest
import zipfile
from pathlib import Path
from xml.etree import ElementTree

HERE = Path(__file__).parent
VSIX = HERE.parent / "commentwrap-vscode.vsix"
CARGO = HERE.parent.parent / "Cargo.toml"
NAMESPACE = {"vsx": "http://schemas.microsoft.com/developer/vsx-schema/2011"}


class Vsix(unittest.TestCase):
    def setUp(self):
        self.archive = zipfile.ZipFile(VSIX)
        self.addCleanup(self.archive.close)
        self.names = set(self.archive.namelist())
        self.package = json.loads(self.archive.read("extension/package.json"))
        self.manifest = ElementTree.fromstring(self.archive.read("extension.vsixmanifest"))

    def test_the_zip_is_complete(self):
        self.assertIsNone(self.archive.testzip())
        self.assertEqual(
            self.names,
            {
                "[Content_Types].xml",
                "extension.vsixmanifest",
                "extension/LICENSE.txt",
                "extension/changelog.md",
                "extension/commentwrap.wasm",
                "extension/extension.js",
                "extension/icon.png",
                "extension/package.json",
                "extension/readme.md",
            },
        )

    def test_every_file_has_a_content_type(self):
        types = ElementTree.fromstring(self.archive.read("[Content_Types].xml"))
        known = {entry.get("Extension") for entry in types}
        self.assertEqual({Path(name).suffix for name in self.names - {"[Content_Types].xml"}}, known)

    def test_the_two_manifests_say_the_same(self):
        identity = self.manifest.find("vsx:Metadata/vsx:Identity", NAMESPACE)
        for attribute, field in {"Id": "name", "Version": "version", "Publisher": "publisher"}.items():
            self.assertEqual(identity.get(attribute), self.package[field])
        engine = self.manifest.find(".//vsx:Property[@Id='Microsoft.VisualStudio.Code.Engine']", NAMESPACE)
        self.assertEqual(engine.get("Value"), self.package["engines"]["vscode"])

    def test_the_version_is_the_one_of_the_program(self):
        self.assertIn(f'version = "{self.package["version"]}"', CARGO.read_text(encoding="utf-8").splitlines())
        self.assertRegex(self.package["version"], r"^\d+\.\d+\.\d+$")

    def test_the_list_of_changes_starts_with_this_version(self):
        changes = self.archive.read("extension/changelog.md").decode()
        self.assertEqual(re.findall(r"^## (.*)$", changes, flags=re.M)[0], self.package["version"])

    def test_the_files_that_the_manifests_name_exist(self):
        assets = [asset.get("Path") for asset in self.manifest.iterfind(".//vsx:Asset", NAMESPACE)]
        metadata = self.manifest.find("vsx:Metadata", NAMESPACE)
        named = [metadata.findtext(f"vsx:{field}", namespaces=NAMESPACE) for field in ("License", "Icon")]
        entries = [f"extension/{self.package[field].removeprefix('./')}" for field in ("main", "browser", "icon")]
        listed = [f"extension/{name}" for name in self.package["files"]]
        self.assertEqual(set(assets + named + entries + listed) - self.names, set())

    def test_it_starts_with_each_language_that_it_knows(self):
        code = self.archive.read("extension/extension.js").decode()
        table = re.search(r"const LANGUAGES = \{(.*?)\n\};", code, flags=re.S).group(1)
        known = re.findall(r'^  "?([\w-]+)"?: "', table, flags=re.M)
        self.assertEqual(self.package["activationEvents"], [f"onLanguage:{language}" for language in known])

    def test_the_commands_and_settings_exist_in_the_code(self):
        code = self.archive.read("extension/extension.js").decode()
        contributes = self.package["contributes"]
        commands = [command["command"] for command in contributes["commands"]]
        self.assertEqual(re.findall(r'registerCommand\("([\w.]+)"', code), commands)
        settings = {f"commentwrap.{name}" for name in re.findall(r'"commentwrap", document\)\.get\("(\w+)"', code)}
        self.assertEqual(settings, set(contributes["configuration"]["properties"]))


if __name__ == "__main__":
    unittest.main()
