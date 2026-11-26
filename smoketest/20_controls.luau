eguidev.fixture("spacecurve.atlas")

local function expect_3d_canvas_painted()
    eguidev.widget("pane.3d.canvas"):expect({ visible = true })
    eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
end

local scan = eguidev.widget("pane.atlas.curve.scan")
scan:scroll_into_view()
scan:click()
eguidev.widget("app.curve.name"):expect({ label = "Scan" })

local size = eguidev.widget("pane.2d.size")
size:set_value(2)
eguidev.widget("pane.2d.size"):expect({ value = 2 })

eguidev.widget("pane.2d.settings.toggle"):click()
eguidev.widget("settings.curve_opacity"):expect({ visible = true })
eguidev.widget("settings.curve_long_jumps"):expect({ visible = true })
eguidev.widget("settings.snake_length"):expect({ visible = true })

eguidev.widget("settings.curve_opacity"):set_value(80)
eguidev.widget("settings.curve_opacity"):expect({ value = 80 })

eguidev.widget("settings.curve_long_jumps"):set_value(true)
eguidev.widget("settings.curve_long_jumps"):expect({ value = true })

eguidev.widget("settings.snake_length"):set_value(12.5)
eguidev.widget("settings.snake_length"):expect({ value = 12.5 })

eguidev.fixture("spacecurve.settings.3d")
expect_3d_canvas_painted()
eguidev.widget("settings.spin_speed"):set_value(25)
eguidev.widget("settings.spin_speed"):expect({ value = 25 })
