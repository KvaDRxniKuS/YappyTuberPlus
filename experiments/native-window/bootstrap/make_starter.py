"""Make/check the small standalone starter package, without build outputs."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import sys

files = {
    'UPDATE.bat': Path('experiments/native-window/bootstrap/UPDATE.bat'),
    'START-MANAGER.bat': Path('experiments/native-window/bootstrap/START-MANAGER.bat'),
    'update.ps1': Path('experiments/native-window/updater/update.ps1'),
}
target = Path('native-test-build/YappyTuberPlus-test-starter.zip')
if '--check' in sys.argv:
    with ZipFile(target) as archive:
        assert set(archive.namelist()) == set(files)
        for name, source in files.items():
            assert archive.read(name).replace(b'\r\n', b'\n') == source.read_bytes().replace(b'\r\n', b'\n'), f'{name} differs'
else:
    with ZipFile(target, 'w', ZIP_DEFLATED) as archive:
        for name, source in files.items():
            archive.write(source, name)
