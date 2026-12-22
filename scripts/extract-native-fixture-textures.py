#!/usr/bin/env python3
"""Decode only the checked-in test fixture using Pillow; never touch user projects.

Usage: PYTHONPATH=.cache/python-fixture python scripts/extract-native-fixture-textures.py [--check]
Requires Pillow 11.3.0. Output is ordered, straight-alpha RGBA8 (100 x 64 x 64).
"""
import base64
import io
import json
import pathlib
import sys
from PIL import Image

root = pathlib.Path(__file__).resolve().parent.parent
source = root / 'benchmarks/mesh-stress-100x100.yappy.json'
target = root / 'benchmarks/mesh-stress-100x100.rgba'
objects = json.loads(source.read_text(encoding='utf-8'))['objects']
if len(objects) != 100:
    raise SystemExit('expected exactly 100 objects in this fixture')
result = bytearray()
for object_ in objects:
    prefix = 'data:image/png;base64,'
    image = object_['image']
    if not image.startswith(prefix):
        raise SystemExit('fixture texture is not an inline PNG')
    decoded = base64.b64decode(image[len(prefix):], validate=True)
    with Image.open(io.BytesIO(decoded)) as png:
        if png.format != 'PNG' or png.size != (64, 64):
            raise SystemExit('unexpected fixture texture dimensions or format')
        result.extend(png.convert('RGBA').tobytes())
if sys.argv[1:] == ['--check']:
    if target.read_bytes() != result:
        raise SystemExit('fixture texture bytes differ; regenerate')
elif not sys.argv[1:]:
    target.write_bytes(result)
else:
    raise SystemExit('usage: extract-native-fixture-textures.py [--check]')
print(f'{len(objects)} inline PNGs decoded, {len(result)} RGBA bytes')
