"""Layout of the installer window, read by dmgbuild (see scripts/package-macos.sh).

Defines come from the command line: -D app=<path to MokkaTerm.app>, -D background=<tiff>,
-D icon=<.icns>. The icon positions match scripts/dmg-background.swift.
"""
import os

app = defines["app"]  # noqa: F821 - provided by dmgbuild
name = os.path.basename(app)

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}
background = defines["background"]  # noqa: F821
icon = defines["icon"]  # noqa: F821 - the icon of the mounted volume

window_rect = ((200, 140), (660, 400))
default_view = "icon-view"
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
icon_size = 128
text_size = 13
arrange_by = None
icon_locations = {name: (165, 190), "Applications": (495, 190)}
