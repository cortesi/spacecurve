eguidev.fixture("spacecurve.allrgb")
local vp = eguidev.root
local viewport_state = vp:state()
assert(viewport_state ~= nil, "root viewport should be present")
local original_size = viewport_state.inner_size
vp:resize({ inner_size = { x = 640, y = 300 } })

local function ready(curve: string)
    eguidev.wait(function()
        local render = eguidev.diagnostic("render")
        local rgb = render.allrgb
        return render.pane == "allrgb" and rgb ~= nil
            and rgb.curve == curve and rgb.complete
    end, { timeout_ms = 30000 })
    local rgb = eguidev.diagnostic("render").allrgb
    assert(rgb.colormap == curve, "both AllRGB traversals must use the selected curve")
    assert(rgb.samples_done == rgb.side * rgb.side, "only display pixels are computed")
    assert(rgb.samples_total < 4096 * 4096, "a small preview must not compute the full image")
    assert(rgb.error == nil, "AllRGB rendering failed")
    local canvas = eguidev.widget("pane.allrgb.canvas")
    local state = canvas:state()
    assert(state ~= nil, "AllRGB canvas should be present")
    local rect = state.rect
    assert(rgb.side <= math.min(rect.max.x - rect.min.x, rect.max.y - rect.min.y),
        "refinement must not exceed the displayed size, even on Retina displays")
    canvas:expect({ painted = { min_colors = 16 } })
    return rgb
end

eguidev.widget("curve.tab.allrgb"):expect({ selected = true })
eguidev.widget("pane.2d.size"):expect({ present = false })
eguidev.widget("pane.3d.size"):expect({ present = false })
eguidev.widget("pane.allrgb.pause"):expect({ present = false })
local first = ready("hilbert")

-- Returning to the same image retains its complete cache.
eguidev.widget("curve.tab.3d"):click()
eguidev.widget("curve.tab.allrgb"):click()
assert(eguidev.diagnostic("render").allrgb.complete, "returning to a finished image must reuse it")
local retained = ready("hilbert")
assert(retained.side == first.side, "tab changes must preserve preview resolution")

-- Output resolution follows the displayed canvas after a resize.
vp:resize({ inner_size = { x = 640, y = 360 } })
eguidev.wait(function()
    local rgb = eguidev.diagnostic("render").allrgb
    return rgb.side > first.side and rgb.complete
end)
vp:resize({ inner_size = { x = 640, y = 300 } })
eguidev.wait(function()
    local rgb = eguidev.diagnostic("render").allrgb
    return rgb.side == first.side and rgb.complete
end)

-- Every standard curve with both 2D and 3D traversals renders its own AllRGB image.
-- Keep this catalog check small; larger sizes and resizing were checked above.
vp:resize({ inner_size = { x = 640, y = 260 } })
local curves: {string} = {
    "coil", "gray", "half-coil", "harmonious-hilbert", "hcurve", "loom",
    "meurthe", "onion", "peano", "scan", "zorder",
}
for _, curve in ipairs(curves) do
    eguidev.widget("app.tab.atlas"):click()
    eguidev.widget("curve.tab.allrgb"):expect({ present = false })
    local card = eguidev.widget("pane.atlas.curve." .. curve)
    card:scroll_into_view()
    card:click()
    eguidev.widget("curve.tab.allrgb"):click()
    if curve == "loom" then
        eguidev.widget("curve.tab.2d"):click()
        local paused_count = eguidev.diagnostic("render").allrgb.samples_done
        eguidev.widget("pane.2d.size"):set_value(0)
        assert(eguidev.diagnostic("render").allrgb.samples_done == paused_count,
            "AllRGB work must stop while another tab is active")
        eguidev.widget("curve.tab.allrgb"):click()
        assert(eguidev.diagnostic("render").allrgb.samples_done >= paused_count,
            "returning to AllRGB must retain earlier work")
    end
    ready(curve)
end

-- Moore cannot offer AllRGB without substituting a different 3D curve.
eguidev.widget("app.tab.atlas"):click()
local moore = eguidev.widget("pane.atlas.curve.moore")
moore:scroll_into_view()
moore:click()
eguidev.widget("curve.tab.2d"):expect({ selected = true })
eguidev.widget("curve.tab.3d"):expect({ present = false })
eguidev.widget("curve.tab.allrgb"):expect({ present = false })
eguidev.widget("pane.allrgb.canvas"):expect({ present = false })
assert(eguidev.diagnostic("render").two_d.curve == "moore")

vp:resize({ inner_size = original_size })
eguidev.fixture("spacecurve.default")
