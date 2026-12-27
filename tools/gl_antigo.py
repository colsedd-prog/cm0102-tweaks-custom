"""Lets tweaks-config.exe open on graphics drivers older than OpenGL 3.3.

eframe asks glutin for an OpenGL context without naming a version, and glutin then demands 3.3 core. On older
drivers that fails, eframe falls back to OpenGL ES, and WGL reports "extension to create ES context with wgl is not
present". egui's renderer only needs 2.0, so this edits the downloaded glutin source to ask for 2.0 instead.
Run after `cargo fetch` and before `cargo build` of the configurator.
"""
import pathlib
import re
import sys

home = pathlib.Path.home() / ".cargo" / "registry" / "src"
files = list(home.glob("*/glutin-0.32*/src/context.rs"))
if not files:
    sys.exit("gl_antigo: glutin 0.32 source not found (run cargo fetch first)")
wanted = re.compile(r"(\((?:_|None),\s*None\)\s*=>\s*)\(GlProfile::Core,\s*Version::new\(3,\s*3\)\)")
for f in files:
    text = f.read_bytes().decode("utf-8")
    new, n = wanted.subn(r"\1(GlProfile::Compatibility, Version::new(2, 0))", text)
    if n != 1:
        sys.exit(f"gl_antigo: expected one default version in {f}, found {n}")
    f.write_bytes(new.encode("utf-8"))
    print(f"gl_antigo: {f} now asks for OpenGL 2.0")
