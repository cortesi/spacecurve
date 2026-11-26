eguidev.fixture("spacecurve.atlas")
eguidev.configure({ animations = true, timeout_ms = 15000 })
local vp = eguidev.root
local original_size = assert(vp:state()).inner_size
vp:resize({ inner_size = { x = 640, y = 500 } })
eguidev.widget("pane.atlas.scroll"):scroll_to({ align = "top" })

local function preview(key: string): any
    local atlas = eguidev.diagnostic("render").atlas
    assert(atlas ~= nil, "Atlas should expose preview state")
    for _, entry in ipairs(atlas.previews) do
        if entry.curve == key then
            return entry
        end
    end
    error("missing Atlas preview for " .. key)
end

local function expect_same_orderings()
    for _, entry in ipairs(eguidev.diagnostic("render").atlas.previews) do
        local rgb = entry.allrgb
        if rgb ~= nil then
            assert(rgb.curve == entry.curve and rgb.colormap == entry.curve,
                "each AllRGB preview must use its own curve for both traversals")
        end
    end
end

local function set_mode(mode: string)
    local control = eguidev.widget("pane.atlas.mode." .. mode)
    control:scroll_into_view()
    control:click()
    control:expect({ selected = true })
    eguidev.wait(function()
        return eguidev.diagnostic("render").atlas.mode == mode
    end)
end

local function card_layout(): { number }
    local card = assert(eguidev.widget("pane.atlas.curve.coil"):state()).rect
    local image = assert(eguidev.widget("pane.atlas.preview.coil"):state()).rect
    return {
        card.max.x - card.min.x, card.max.y - card.min.y,
        image.max.x - image.min.x, image.max.y - image.min.y,
        image.min.x - card.min.x, image.min.y - card.min.y,
    }
end

local function expect_layout(expected: { number })
    for index, value in ipairs(card_layout()) do
        assert(math.abs(value - expected[index]) < 0.5,
            "changing Atlas mode should preserve card and preview geometry")
    end
    eguidev.widget("pane.atlas.preview.coil"):expect({
        within = eguidev.widget("pane.atlas.curve.coil"),
    })
end

eguidev.widget("pane.atlas.mode.2d"):expect({ selected = true })
assert(eguidev.diagnostic("render").atlas.mode == "2d")
local initial_layout = card_layout()
assert(preview("coil").allrgb == nil, "2D mode should not start AllRGB work")

-- Gallery rotation and snakes run while the individual curve stays paused.
set_mode("3d")
expect_layout(initial_layout)
eguidev.widget("pane.atlas.preview.coil"):expect({ painted = { min_colors = 4 } })
assert(preview("coil").supports_3d == true)
assert(preview("moore").supports_3d == true)
assert(eguidev.diagnostic("render").settings.snake_enabled == false,
    "the fixture should leave individual snake animation disabled")
assert(preview("coil").snake_segments > 0, "visible 3D cards should draw a snake")
assert(preview("zorder").snake_segments == 0, "offscreen 3D cards should do no snake work")
local first_angle = eguidev.diagnostic("render").atlas.rotation_angle
local first_snake_offset = preview("coil").snake_offset
eguidev.wait(function()
    return eguidev.diagnostic("render").atlas.rotation_angle ~= first_angle
        and preview("coil").snake_offset ~= first_snake_offset
end, { timeout_ms = 5000 })
assert(preview("zorder").snake_segments == 0)
assert(eguidev.diagnostic("render").three_d.snake_offset == 0,
    "Atlas animation must not advance the individual curve's snake")

eguidev.widget("pane.atlas.curve.coil"):click()
eguidev.widget("curve.tab.3d"):expect({ selected = true })
eguidev.widget("pane.3d.pause"):expect({ selected = true })
eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
assert(eguidev.diagnostic("render").three_d.curve == "coil")
assert(eguidev.diagnostic("render").three_d.snake_segments == 0,
    "opening the curve must preserve its disabled snake setting")
eguidev.widget("app.tab.atlas"):click()
assert(eguidev.diagnostic("render").atlas.mode == "3d", "returning should retain Atlas mode")

-- Moore's spatial card has its own snake and opens the real 3D curve.
local moore = eguidev.widget("pane.atlas.curve.moore")
moore:scroll_into_view()
assert(preview("moore").snake_segments > 0)
eguidev.widget("pane.atlas.preview.moore"):expect({ painted = { min_colors = 4 } })
moore:click()
eguidev.widget("curve.tab.3d"):expect({ selected = true })
eguidev.widget("curve.tab.allrgb"):expect({ visible = true })
eguidev.widget("pane.3d.canvas"):expect({ painted = { min_colors = 3 } })
assert(eguidev.diagnostic("render").three_d.curve == "moore")
eguidev.widget("app.tab.atlas"):click()
assert(eguidev.diagnostic("render").atlas.mode == "3d")

-- Only visible AllRGB previews begin work, at their displayed resolution.
set_mode("allrgb")
expect_layout(initial_layout)
eguidev.widget("pane.atlas.curve.zorder"):expect({ visible = false })
assert(preview("zorder").allrgb == nil, "offscreen images should remain unstarted")
eguidev.wait(function()
    local rgb = preview("coil").allrgb
    return rgb ~= nil and rgb.complete
end)
local completed = preview("coil").allrgb
local image = assert(eguidev.widget("pane.atlas.preview.coil"):state()).rect
local display_side = math.floor(math.min(image.max.x - image.min.x, image.max.y - image.min.y))
assert(completed.side == display_side, "Atlas must compute one sample per displayed pixel")
assert(completed.source_side == 4096, "previews should sample the full AllRGB source")
assert(completed.samples_done == display_side * display_side)
assert(completed.samples_total == completed.samples_done and completed.error == nil)
expect_same_orderings()
eguidev.widget("pane.atlas.preview.coil"):expect({ painted = { min_colors = 16 } })
assert(preview("zorder").allrgb == nil, "visible refinement must not start offscreen work")

-- Switching presentation retains completed work and the same card layout.
for _, mode in ipairs({ "2d", "3d", "allrgb" }) do
    set_mode(mode)
    expect_layout(initial_layout)
    local retained = preview("coil").allrgb
    assert(retained.complete and retained.samples_done == completed.samples_done,
        "mode changes should reuse completed AllRGB previews")
    assert(retained.side == completed.side, "mode changes should preserve image resolution")
end

-- Scrolling starts previously hidden work; clicking opens that curve's AllRGB view.
local zorder = eguidev.widget("pane.atlas.curve.zorder")
zorder:scroll_into_view()
eguidev.wait(function()
    local rgb = preview("zorder").allrgb
    return rgb ~= nil and rgb.complete
end)
eguidev.widget("pane.atlas.preview.zorder"):expect({ painted = { min_colors = 16 } })
assert(preview("coil").allrgb.samples_done == completed.samples_done,
    "scrolling away should retain completed previews")
zorder:click()
eguidev.widget("curve.tab.allrgb"):expect({ selected = true })
eguidev.wait(function()
    local render = eguidev.diagnostic("render")
    return render.pane == "allrgb" and render.allrgb ~= nil
        and render.allrgb.curve == "zorder" and render.allrgb.complete
end)
eguidev.widget("pane.allrgb.canvas"):expect({ painted = { min_colors = 16 } })
local selected_rgb = eguidev.diagnostic("render").allrgb
assert(selected_rgb.colormap == selected_rgb.curve,
    "the selected curve must also supply the 3D RGB traversal")
eguidev.widget("app.tab.atlas"):click()
assert(eguidev.diagnostic("render").atlas.mode == "allrgb")
assert(preview("zorder").allrgb.complete, "returning should keep the finished card image")
expect_same_orderings()

-- Moore's AllRGB preview uses its own 3D traversal and opens the matching image.
moore:scroll_into_view()
eguidev.wait(function()
    local rgb = preview("moore").allrgb
    return rgb ~= nil and rgb.complete
end)
assert(preview("moore").allrgb.colormap == "moore")
eguidev.widget("pane.atlas.preview.moore"):expect({ painted = { min_colors = 16 } })
moore:click()
eguidev.widget("curve.tab.3d"):expect({ visible = true })
eguidev.widget("curve.tab.allrgb"):expect({ selected = true })
eguidev.wait(function()
    local rgb = eguidev.diagnostic("render").allrgb
    return rgb ~= nil and rgb.complete and rgb.curve == "moore"
end)
assert(eguidev.diagnostic("render").allrgb.colormap == "moore")
eguidev.widget("pane.allrgb.canvas"):expect({ painted = { min_colors = 16 } })
eguidev.widget("app.tab.atlas"):click()
assert(eguidev.diagnostic("render").atlas.mode == "allrgb")
assert(preview("moore").allrgb.complete)
expect_same_orderings()

vp:resize({ inner_size = original_size })
eguidev.fixture("spacecurve.default")
