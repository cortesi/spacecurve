eguidev.fixture("spacecurve.atlas")
local vp = eguidev.root

local function expect_3d_canvas_painted()
    eguidev.widget("pane.3d.canvas"):expect({ visible = true })
    eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
end

local cards = vp:widgets({ id_prefix = "pane.atlas.curve." })
assert(#cards >= 13, "expected all 13 standard curves in the atlas")
local rendered = 0

for _, card in ipairs(cards) do
    local name = assert(assert(card:state()).label, "atlas cards should name their curves")
    local key = string.sub(card.id, #"pane.atlas.curve." + 1)
    card:scroll_into_view()
    card:click()
    if key == "moore" then
        eguidev.widget("curve.tab.3d"):expect({ present = false })
    else
        eguidev.widget("curve.tab.3d"):click()
        eguidev.widget("app.curve.name"):expect({ label = name })
        eguidev.wait(function()
            local render = eguidev.diagnostic("render")
            return render.pane == "3d" and render.three_d.curve == key
        end)
        expect_3d_canvas_painted()
        rendered += 1
    end
    eguidev.widget("app.tab.atlas"):click()
end
assert(rendered >= 12, "expected every standard 3D curve to render")

-- Verify all 3D sizes render for the default curve
eguidev.fixture("spacecurve.3d")
eguidev.widget("pane.3d.size"):expect({ visible = true })

local size = eguidev.widget("pane.3d.size")
local size_state = assert(size:state())
local size_options = size_state.options :: { string }
assert(#size_options >= 4, "expected at least 4 3D size options")

for i in ipairs(size_options) do
    size:set_value(i - 1)
    eguidev.widget("pane.3d.size"):wait(function(w)
        return w ~= nil and w.value == i - 1
    end)
    expect_3d_canvas_painted()
end
