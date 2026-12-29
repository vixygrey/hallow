-- Hallow's changes to the Hyprland config CachyOS's edition puts in a new home.
-- hyprland.lua loads this file through the require line ./install keeps at its
-- end, after CachyOS's config, so each setting here wins. Noctalia's hyprland
-- template paints the borders from the Estate palette.

hl.config({
    general = {
        border_size = 2,
        gaps_in = 4,
        gaps_out = 8,
    },
    decoration = {
        rounding = 6,
    },
    input = {
        touchpad = {
            natural_scroll = false,
            tap_to_click = false,
            tap_and_drag = false,
            clickfinger_behavior = true,
            middle_button_emulation = false,
            disable_while_typing = true,
            scroll_factor = 1.0,
        },
    },
})

-- CachyOS's binds.lua opens Firefox, Dolphin and GNOME Text Editor with these
-- keys. hl.unbind removes every earlier bind of a key, written in the same case.
hl.unbind("SUPER + W")
hl.bind("SUPER + W", hl.dsp.exec_cmd("uwsm app -- zen-browser"))
hl.unbind("SUPER + E")
hl.bind("SUPER + E", hl.dsp.exec_cmd("uwsm app -- luciole"))
hl.unbind("SUPER + T")
hl.bind("SUPER + T", hl.dsp.exec_cmd("uwsm app -- kitty -e hx"))
