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

-- dev-laptop's panel, 2880x1920 at 280x190 mm, at the scale Hallow's Umbriel
-- config gives it: 1.875 divides the panel evenly, into 1536x1024. Hyprland
-- matches desc: by the start of the panel's description and tries its rules
-- from the last, so this one wins over CachyOS's rule for every monitor, and
-- no other monitor matches it.
hl.monitor({
    output = "desc:China Star Optoelectronics Technology Co. Ltd MND508ZB1-1",
    mode = "preferred",
    position = "auto",
    scale = "1.875",
})
