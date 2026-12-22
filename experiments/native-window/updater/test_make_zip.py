"""Create arbitrary test ZIP names without Windows ZipArchive name filtering."""
import json
import os
import zipfile

with zipfile.ZipFile(os.environ['YAPPY_TEST_ZIP'], 'w') as archive:
    for name in json.loads(os.environ['YAPPY_TEST_ENTRIES']):
        entry = zipfile.ZipInfo(name)
        entry.create_system = 3
        entry.external_attr = 0xa2000000 if name == os.environ.get('YAPPY_TEST_LINKED', '') else 0x01800000
        archive.writestr(entry, b'' if name.endswith('/') else b'A')
