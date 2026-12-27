#!/usr/bin/env python3
"""Makes commentwrap-vscode.vsix, the file that VS Code installs. Run page/build.sh first.

A .vsix is a zip with the files of the extension in extension/, and two of XML that say what is in it:
https://code.visualstudio.com/api/working-with-extensions/publishing-extension
https://github.com/microsoft/vscode-vsce/blob/main/src/package.ts
"""

import json
import re
import shutil
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

HERE = Path(__file__).parent
ROOT = HERE.parent
BUILD = HERE / "build"
VSIX = HERE / "commentwrap-vscode.vsix"

# Each one after those that it imports.
MODULES = [
    ROOT / "page/commentwrap.js",
    HERE / "src/languages.js",
    HERE / "src/limits.js",
    HERE / "src/places.js",
    HERE / "src/extension.js",
]
CONTENT_TYPES = {
    ".js": "application/javascript",
    ".json": "application/json",
    ".md": "text/markdown",
    ".png": "image/png",
    ".txt": "text/plain",
    ".vsixmanifest": "text/xml",
    ".wasm": "application/wasm",
}
ASSETS = {
    "Microsoft.VisualStudio.Code.Manifest": "extension/package.json",
    "Microsoft.VisualStudio.Services.Content.Details": "extension/readme.md",
    "Microsoft.VisualStudio.Services.Content.Changelog": "extension/changelog.md",
    "Microsoft.VisualStudio.Services.Content.License": "extension/LICENSE.txt",
    "Microsoft.VisualStudio.Services.Icons.Default": "extension/icon.png",
}
# So that the same files always give the same .vsix.
FIXED_DATE = (1980, 1, 1, 0, 0, 0)


def bundle():
    """Joins the modules, because in the browser an extension can only have one file."""
    parts = ['"use strict";\nconst vscode = require("vscode");\nconst modules = {};\n']
    for path in MODULES:
        code = path.read_text(encoding="utf-8")
        code = code.replace('import * as vscode from "vscode";\n', "")
        code = re.sub(r'^import (\{.*\}) from ".*?([\w-]+\.js)";$', r'const \1 = modules["\2"];', code, flags=re.M)
        names = re.findall(r"^export (?:async )?(?:function|const) (\w+)", code, flags=re.M)
        code = re.sub(r"^export ", "", code, flags=re.M)
        if re.search(r"^(import|export) ", code, flags=re.M):
            raise SystemExit(f"{path}: this kind of import or export is not known")
        parts.append(f'modules["{path.name}"] = (() => {{\n{code}return {{ {", ".join(names)} }};\n}})();\n')
    parts.append(f'module.exports = modules["{MODULES[-1].name}"];\n')
    return "\n".join(parts)


def package():
    """The package.json, with the version of the program."""
    cargo = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "(.*)"$', cargo, flags=re.M).group(1)
    manifest = json.loads((HERE / "package.json").read_text(encoding="utf-8"))
    return {**manifest, "version": version}


def vsix_manifest(manifest):
    repository = manifest["repository"]["url"]
    properties = {
        "Microsoft.VisualStudio.Code.Engine": manifest["engines"]["vscode"],
        "Microsoft.VisualStudio.Code.ExtensionDependencies": "",
        "Microsoft.VisualStudio.Code.ExtensionPack": "",
        "Microsoft.VisualStudio.Code.ExtensionKind": "workspace,web",
        "Microsoft.VisualStudio.Code.LocalizedLanguages": "",
        "Microsoft.VisualStudio.Code.ExecutesCode": "true",
        "Microsoft.VisualStudio.Services.Links.Source": repository,
        "Microsoft.VisualStudio.Services.Links.Getstarted": repository,
        "Microsoft.VisualStudio.Services.Links.GitHub": repository,
        "Microsoft.VisualStudio.Services.Links.Support": manifest["bugs"]["url"],
        "Microsoft.VisualStudio.Services.Links.Learn": manifest["homepage"],
        "Microsoft.VisualStudio.Services.GitHubFlavoredMarkdown": "true",
        "Microsoft.VisualStudio.Services.Branding.Color": manifest["galleryBanner"]["color"],
        "Microsoft.VisualStudio.Services.Branding.Theme": manifest["galleryBanner"]["theme"],
        "Microsoft.VisualStudio.Services.Content.Pricing": "Free",
    }
    languages = [event.removeprefix("onLanguage:") for event in manifest["activationEvents"]]
    # Without the last one, the store does not offer it to the browser version of VS Code.
    tags = ",".join([*manifest["keywords"], "keybindings", *languages, "__web_extension"])
    property_lines = "\n".join(
        f"      <Property Id={quoteattr(name)} Value={quoteattr(value)} />" for name, value in properties.items()
    )
    asset_lines = "\n".join(
        f'    <Asset Type="{kind}" Path="{path}" Addressable="true" />' for kind, path in ASSETS.items()
    )
    return f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" \
xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id={quoteattr(manifest["name"])} Version={quoteattr(manifest["version"])} \
Publisher={quoteattr(manifest["publisher"])} />
    <DisplayName>{escape(manifest["displayName"])}</DisplayName>
    <Description xml:space="preserve">{escape(manifest["description"])}</Description>
    <Tags>{escape(tags)}</Tags>
    <Categories>{escape(",".join(manifest["categories"]))}</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
{property_lines}
    </Properties>
    <License>extension/LICENSE.txt</License>
    <Icon>extension/{escape(manifest["icon"])}</Icon>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code" />
  </Installation>
  <Dependencies />
  <Assets>
{asset_lines}
  </Assets>
</PackageManifest>
"""


def content_types():
    types = "".join(
        f'<Default Extension="{extension}" ContentType="{kind}"/>' for extension, kind in CONTENT_TYPES.items()
    )
    namespace = "http://schemas.openxmlformats.org/package/2006/content-types"
    return f'<?xml version="1.0" encoding="utf-8"?>\n<Types xmlns="{namespace}">{types}</Types>\n'


def write_build():
    shutil.rmtree(BUILD, ignore_errors=True)
    folder = BUILD / "extension"
    folder.mkdir(parents=True)
    manifest = package()
    texts = {
        BUILD / "extension.vsixmanifest": vsix_manifest(manifest),
        BUILD / "[Content_Types].xml": content_types(),
        folder / "package.json": json.dumps(manifest, indent=2) + "\n",
        folder / "extension.js": bundle(),
    }
    for path, text in texts.items():
        path.write_text(text, encoding="utf-8", newline="\n")
    shutil.copy(HERE / "README.md", folder / "readme.md")
    shutil.copy(HERE / "CHANGELOG.md", folder / "changelog.md")
    shutil.copy(HERE / "icon.png", folder)
    shutil.copy(ROOT / "LICENSE", folder / "LICENSE.txt")
    shutil.copy(ROOT / "page/commentwrap.wasm", folder)


def zip_build():
    with zipfile.ZipFile(VSIX, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(path for path in BUILD.rglob("*") if path.is_file()):
            entry = zipfile.ZipInfo(path.relative_to(BUILD).as_posix(), FIXED_DATE)
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, path.read_bytes())


if __name__ == "__main__":
    write_build()
    zip_build()
    print(f"{VSIX.name}: {VSIX.stat().st_size} bytes")
