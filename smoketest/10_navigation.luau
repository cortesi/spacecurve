eguidev.fixture("spacecurve.atlas")

local function expect_atlas_navigation()
    eguidev.widget("pane.atlas"):expect({ visible = true })
    eguidev.widget("app.tab.atlas"):expect({ selected = true })
    eguidev.widget("app.curve.name"):expect({ present = false })
    eguidev.widget("curve.tab.2d"):expect({ present = false })
    eguidev.widget("curve.tab.3d"):expect({ present = false })
    eguidev.widget("app.tab.2d"):expect({ present = false })
    eguidev.widget("app.tab.3d"):expect({ present = false })
end

local function expect_2d_canvas_painted()
    eguidev.widget("pane.2d.canvas"):expect({ visible = true })
    eguidev.widget("pane.2d.canvas"):expect({ painted = { min_colors = 4 } })
end

local function expect_3d_canvas_painted()
    eguidev.widget("pane.3d.canvas"):expect({ visible = true })
    eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
end

expect_atlas_navigation()
local hilbert = eguidev.widget("pane.atlas.curve.hilbert")
hilbert:scroll_into_view()
hilbert:click()
eguidev.widget("app.curve.name"):expect({ visible = true, label = "Hilbert" })
eguidev.widget("curve.tab.2d"):expect({ selected = true })
expect_2d_canvas_painted()

eguidev.widget("curve.tab.3d"):click()
eguidev.widget("curve.tab.3d"):expect({ selected = true })
eguidev.widget("pane.3d.curve"):expect({ present = false })
eguidev.widget("pane.3d.size"):expect({ visible = true })
eguidev.widget("pane.3d.pause"):expect({ visible = true })
expect_3d_canvas_painted()

eguidev.widget("pane.3d.pause"):click()
local resumed = eguidev.widget("pane.3d.pause"):wait(function(widget)
    return widget ~= nil and widget.selected == false
end)
assert(resumed ~= nil, "pause button should remain present after click")
assert(resumed.selected == false, "pause button should report resumed state after click")

eguidev.widget("app.about.toggle"):click()
eguidev.widget("dialog.about"):expect({ visible = true })
eguidev.widget("dialog.about.heading"):expect({ visible = true })
eguidev.widget("dialog.about.close"):click()
eguidev.widget("dialog.about"):expect({ present = false })

-- Changing dimensions closes settings while keeping the selected curve.
eguidev.widget("pane.3d.settings.toggle"):click()
eguidev.widget("settings.spin_speed"):expect({ visible = true })
eguidev.widget("curve.tab.2d"):click()
eguidev.widget("settings.spin_speed"):expect({ present = false })
eguidev.widget("settings.curve_opacity"):expect({ present = false })
eguidev.widget("app.curve.name"):expect({ label = "Hilbert" })
expect_2d_canvas_painted()

eguidev.widget("pane.2d.settings.toggle"):click()
eguidev.widget("settings.curve_opacity"):expect({ visible = true })
eguidev.widget("app.tab.atlas"):click()
eguidev.widget("settings.curve_opacity"):expect({ present = false })
expect_atlas_navigation()
