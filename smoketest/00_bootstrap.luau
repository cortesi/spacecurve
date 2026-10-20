local available = eguidev.fixtures()
assert(#available >= 6, "spacecurve should advertise the fixture set")

local fixture_names = {}
for _, fixture_info in ipairs(available) do
    fixture_names[fixture_info.name] = true
    if fixture_info.name == "spacecurve.default" then
        assert(#fixture_info.ready >= 1, "spacecurve.default should advertise ready conditions")
    end
end

assert(fixture_names["spacecurve.default"], "spacecurve.default fixture should exist")
assert(fixture_names["spacecurve.atlas"], "spacecurve.atlas fixture should exist")
assert(fixture_names["spacecurve.settings.3d"], "spacecurve.settings.3d fixture should exist")

eguidev.fixture("spacecurve.default")

eguidev.widget("app.title"):expect({ visible = true })
eguidev.widget("app.tab.atlas"):expect({ visible = true })
eguidev.widget("app.curve.name"):expect({ visible = true, label = "Hilbert" })
eguidev.widget("curve.tab.2d"):expect({ visible = true, selected = true })
eguidev.widget("curve.tab.3d"):expect({ visible = true, selected = false })
eguidev.widget("pane.2d.size"):expect({ visible = true })
eguidev.widget("pane.2d.pause"):expect({ visible = true })
eguidev.widget("pane.2d.curve"):expect({ present = false })
eguidev.widget("app.tab.2d"):expect({ present = false })
eguidev.widget("app.tab.3d"):expect({ present = false })
