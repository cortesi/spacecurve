eguidev.fixture("spacecurve.atlas")

local function open_curve(key: string)
    local card = eguidev.widget("pane.atlas.curve." .. key)
    card:scroll_into_view()
    card:click()
    eguidev.widget("curve.tab.2d"):expect({ selected = true })
    eguidev.widget("pane.2d.canvas"):expect({ visible = true })
end

local function expect_selection(key: string, pane: string, size_2d: number, size_3d: number)
    eguidev.wait(function()
        local render = eguidev.diagnostic("render")
        return render.pane == pane
            and render.two_d.curve == key
            and render.three_d.curve == key
            and render.two_d.size == size_2d
            and render.three_d.size == size_3d
    end)
end

open_curve("harmonious-hilbert")
expect_selection("harmonious-hilbert", "2d", 16, 8)
eguidev.widget("pane.2d.size"):set_value(3)
eguidev.widget("pane.2d.size"):expect({ value = 3 })

eguidev.widget("curve.tab.3d"):click()
eguidev.widget("app.curve.name"):expect({ label = "Harmonious Hilbert" })
expect_selection("harmonious-hilbert", "3d", 32, 8)
eguidev.widget("pane.3d.size"):set_value(2)
eguidev.widget("pane.3d.size"):expect({ value = 2 })
eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })

-- Each dimension keeps its size when switching views or reopening this curve.
eguidev.widget("curve.tab.2d"):click()
expect_selection("harmonious-hilbert", "2d", 32, 16)
eguidev.widget("pane.2d.size"):expect({ value = 3 })
eguidev.widget("app.tab.atlas"):click()
open_curve("harmonious-hilbert")
expect_selection("harmonious-hilbert", "2d", 32, 16)
eguidev.widget("curve.tab.3d"):click()
expect_selection("harmonious-hilbert", "3d", 32, 16)
eguidev.widget("pane.3d.size"):expect({ value = 2 })

-- Moore opens its own spatial curve, without inheriting the previous settings.
eguidev.widget("app.tab.atlas"):click()
open_curve("moore")
eguidev.widget("app.curve.name"):expect({ label = "Moore" })
eguidev.widget("curve.tab.3d"):expect({ visible = true })
eguidev.widget("pane.3d.canvas"):expect({ present = false })
eguidev.wait(function()
    local render = eguidev.diagnostic("render")
    return render.pane == "2d"
        and render.two_d.curve == "moore"
        and render.three_d.curve == "moore"
        and render.two_d.size == 16
end)
eguidev.widget("pane.2d.canvas"):expect({ painted = { min_colors = 4 } })
eguidev.widget("curve.tab.3d"):click()
expect_selection("moore", "3d", 16, 8)
eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
eguidev.widget("curve.tab.allrgb"):expect({ visible = true })

-- A ternary curve restores the 3D choice with valid, independent default sizes.
eguidev.widget("app.tab.atlas"):click()
open_curve("meurthe")
eguidev.widget("app.curve.name"):expect({ label = "Meurthe" })
expect_selection("meurthe", "2d", 27, 9)
eguidev.widget("curve.tab.3d"):click()
expect_selection("meurthe", "3d", 27, 9)
eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
eguidev.widget("curve.tab.2d"):click()
expect_selection("meurthe", "2d", 27, 9)
eguidev.widget("pane.2d.canvas"):expect({ painted = { min_colors = 4 } })
