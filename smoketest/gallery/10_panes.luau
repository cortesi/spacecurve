--!strict

-- The gallery of the native GUI: one page for each fixture. `edev gallery`
-- captures these pages, and `edev smoke` runs them as checks with no capture.
local gallery = require("edev/gallery")

-- The window sizes of a page. The `readme` size is the 3D view of the README
-- alone.
local WINDOW = { "default", "large" }

-- How far a drag turns the 3D view, in points. A fixed distance gives the same
-- angle at each window size.
local TURN = 60

-- Waits until the AllRGB image of the selected curve has every display pixel.
local function allrgb_complete()
    eguidev.wait(function()
        local render = eguidev.diagnostic("render")
        local rgb = render.allrgb
        return render.pane == "allrgb" and rgb ~= nil and rgb.complete
    end, { timeout_ms = 30000 })
    local rgb = eguidev.diagnostic("render").allrgb
    assert(rgb.error == nil, "AllRGB rendering failed")
    assert(rgb.samples_done == rgb.side * rgb.side, "the image should be complete")
end

return gallery.pages({
    {
        id = "atlas",
        group = "Curves",
        title = "Atlas",
        caption = "The gallery of the available curves, in 2D mode.",
        fixture = "spacecurve.atlas",
        marker = "pane.atlas",
        sizes = WINDOW,
        check = function()
            eguidev.widget("pane.atlas.mode.2d"):expect({ selected = true })
            eguidev.widget("pane.atlas.preview.hilbert"):expect({ painted = { min_colors = 2 } })
        end,
    },
    {
        id = "2d",
        group = "Curves",
        title = "2D view",
        caption = "The Hilbert curve in 2D, paused.",
        fixture = "spacecurve.default",
        marker = "pane.2d.canvas",
        sizes = WINDOW,
        check = function()
            eguidev.widget("curve.tab.2d"):expect({ selected = true })
            eguidev.widget("pane.2d.canvas"):expect({ painted = { min_colors = 2 } })
        end,
    },
    {
        id = "3d",
        group = "Curves",
        title = "3D view",
        caption = "The Hilbert curve in 3D, turned by a drag, paused, with the snake on. The README shows the `readme` size.",
        tags = { "readme" },
        fixture = "spacecurve.3d",
        prepare = function(viewport)
            eguidev.widget("pane.3d.settings.toggle"):click()
            eguidev.widget("settings.snake_enabled"):set_value(true)
            viewport:key("escape")
            eguidev.widget("settings.panel"):wait({ present = false })
            local canvas = eguidev.widget("pane.3d.canvas")
            local rect = assert(canvas:state()).rect
            canvas:drag_relative({ x = 0.5 + TURN / (rect.max.x - rect.min.x), y = 0.5 })
        end,
        marker = "pane.3d.canvas",
        check = function()
            eguidev.widget("curve.tab.3d"):expect({ selected = true })
            local render = eguidev.diagnostic("render")
            assert(render.settings.snake_enabled, "the snake should be on")
            assert(render.three_d.rotation_angle ~= 0, "the drag should turn the view")
            eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
        end,
    },
    {
        id = "allrgb",
        group = "Curves",
        title = "AllRGB",
        caption = "The AllRGB image of the Hilbert curve, at the resolution of the display.",
        fixture = "spacecurve.allrgb",
        marker = "pane.allrgb.canvas",
        sizes = WINDOW,
        check = function()
            allrgb_complete()
            eguidev.widget("pane.allrgb.canvas"):expect({ painted = { min_colors = 16 } })
        end,
    },
    {
        id = "settings-2d",
        group = "Overlays",
        title = "2D settings",
        caption = "The settings panel of the 2D view.",
        fixture = "spacecurve.settings.2d",
        marker = "settings.panel",
        sizes = WINDOW,
        check = function()
            eguidev.widget("settings.snake_enabled"):expect({ visible = true })
            eguidev.widget("settings.spin_speed"):expect({ present = false })
        end,
    },
    {
        id = "settings-3d",
        group = "Overlays",
        title = "3D settings",
        caption = "The settings panel of the 3D view, with the spin speed.",
        fixture = "spacecurve.settings.3d",
        marker = "settings.panel",
        sizes = WINDOW,
        check = function()
            eguidev.widget("settings.spin_speed"):expect({ visible = true })
        end,
    },
    {
        id = "about",
        group = "Overlays",
        title = "About",
        caption = "The About dialog over the 2D view.",
        fixture = "spacecurve.about",
        marker = "dialog.about",
        sizes = WINDOW,
    },
})
