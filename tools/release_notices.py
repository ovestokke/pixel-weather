#!/usr/bin/env python3
"""Collect redistribution notices for the locked Cargo graph and native runtime."""
import argparse
from html.parser import HTMLParser
import json
import os
from pathlib import Path
import subprocess


class CopyrightText(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts = []
        self.in_body = False

    def handle_starttag(self, tag, attrs):
        if tag == 'body':
            self.in_body = True
        if self.in_body and tag in {'br', 'h1', 'h2', 'h3', 'h4', 'p', 'li', 'pre'}:
            self.parts.append('\n')

    def handle_endtag(self, tag):
        if tag == 'body':
            self.in_body = False
        elif self.in_body and tag in {'h1', 'h2', 'h3', 'h4', 'p', 'li', 'pre'}:
            self.parts.append('\n')

    def handle_data(self, data):
        if self.in_body:
            self.parts.append(data)


def section(out, label, path):
    contents = path.read_text(encoding='utf-8')
    if path.suffix == '.html':
        parser = CopyrightText()
        parser.feed(contents)
        contents = ''.join(parser.parts)
    assert contents.strip(), f'empty redistribution notice: {path}'
    out.write(f'\n----- {label} -----\n\n{contents.strip()}\n')


def cargo_notices(out, target):
    metadata = json.loads(subprocess.check_output([
        'cargo', 'metadata', '--locked', '--offline', '--format-version', '1',
        '--filter-platform', target,
    ]))
    resolved = {node['id'] for node in metadata['resolve']['nodes']}
    packages = sorted((p for p in metadata['packages'] if p['source'] and p['id'] in resolved),
                      key=lambda p: (p['name'], p['version']))
    for p in packages:
        name = f"{p['name']} {p['version']}"
        root = Path(p['manifest_path']).parent
        files = {f for f in root.iterdir() if f.is_file() and
                 f.name.upper().startswith(('LICENSE', 'COPYRIGHT', 'COPYING', 'NOTICE'))}
        if p.get('license_file'):
            files.add(root / p['license_file'])
        if not files:
            raise SystemExit(f'No redistribution notices found for {name}; inspect this dependency.')
        out.write(f"\nCargo dependency: {name} ({p['license'] or p['license_file']})\n")
        for path in sorted(files):
            section(out, f'{name}: {path.name}', path)


def runtime_notices(out):
    sysroot = Path(subprocess.check_output([os.environ.get('RUSTC', 'rustc'), '--print', 'sysroot'], text=True).strip())
    rust = sysroot / 'share/doc/rust'
    section(out, 'Rust standard library copyright', rust / 'COPYRIGHT-library.html')
    for path in sorted((rust / 'licenses').glob('*.txt')):
        section(out, f'Rust toolchain license: {path.name}', path)
    musl = Path(os.environ.get('MUSL_COPYRIGHT', '/usr/share/doc/musl/copyright'))
    if not musl.is_file():
        raise SystemExit(
            f'Missing musl copyright file: {musl} (set MUSL_COPYRIGHT on non-Debian systems).'
        )
    compiler = os.environ.get('COMPILER_COPYRIGHT')
    if not compiler:
        cc = os.environ.get('MUSL_CC', 'gcc')
        version = subprocess.check_output([cc, '-dumpversion'], text=True).strip().split('.')[0]
        compiler = f'/usr/share/doc/gcc-{version}-base/copyright'
    compiler_path = Path(compiler)
    if not compiler_path.is_file():
        raise SystemExit(
            f'Missing compiler copyright file: {compiler_path} '
            '(set COMPILER_COPYRIGHT on non-Debian systems).'
        )
    section(out, 'musl libc copyright', musl)
    section(out, 'C compiler and runtime copyright', compiler_path)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('target')
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    with args.output.open('w', encoding='utf-8', newline='\n') as output:
        output.write('Pixel Weather third-party notices (Linux musl releases)\n')
        output.write('Cargo notices include build dependencies to preserve all upstream terms.\n')
        cargo_notices(output, args.target)
        runtime_notices(output)
