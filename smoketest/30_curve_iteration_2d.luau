eguidev.fixture("spacecurve.atlas")
local vp = eguidev.root

local function expect_2d_canvas_painted()
    eguidev.widget("pane.2d.canvas"):expect({ visible = true })
    -- A static curve can use just its line color and the background.
    eguidev.widget("pane.2d.canvas"):expect({ painted = { min_colors = 2 } })
end

local cards = vp:widgets({ id_prefix = "pane.atlas.curve." })
assert(#cards >= 13, "expected all 13 standard curves in the atlas")

for _, card in ipairs(cards) do
    local name = assert(assert(card:state()).label, "atlas cards should name their curves")
    local key = string.sub(card.id, #"pane.atlas.curve." + 1)
    card:scroll_into_view()
    card:click()
    eguidev.widget("app.curve.name"):expect({ label = name })
    eguidev.wait(function()
        local render = eguidev.diagnostic("render")
        return render.pane == "2d"
            and render.two_d.curve == key
            and render.two_d.screen_points == render.two_d.size ^ 2
    end)
    expect_2d_canvas_painted()
    eguidev.widget("app.tab.atlas"):click()
end

-- Verify all sizes render for the default curve
eguidev.fixture("spacecurve.default")
eguidev.widget("pane.2d.size"):expect({ visible = true })

local size = eguidev.widget("pane.2d.size")
local size_state = assert(size:state())
local size_options = size_state.options :: { string }
assert(#size_options >= 4, "expected at least 4 size options")

for i in ipairs(size_options) do
    size:set_value(i - 1)
    eguidev.widget("pane.2d.size"):wait(function(w)
        return w ~= nil and w.value == i - 1
    end)
    if i == 1 then
        eguidev.widget("pane.2d.canvas"):expect({ visible = true })
    else
        expect_2d_canvas_painted()
    end
end
