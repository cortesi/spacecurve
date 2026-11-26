eguidev.fixture("spacecurve.default")
local vp = eguidev.root
eguidev.widget("curve.info_toggle"):expect({ visible = true })

-- The shared info panel closes with its toggle and Escape.
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ visible = true })
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ present = false })

eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ visible = true })
vp:key("Escape")
eguidev.widget("curve.info_pane"):expect({ present = false })

-- Changing dimensions closes the panel; it can reopen in the new view.
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ visible = true })
eguidev.widget("curve.tab.3d"):click()
eguidev.widget("curve.info_pane"):expect({ present = false })
eguidev.widget("app.curve.name"):expect({ label = "Hilbert" })
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ visible = true })

-- Returning to the atlas closes curve-specific UI.
eguidev.widget("app.tab.atlas"):click()
eguidev.widget("curve.info_pane"):expect({ present = false })
eguidev.widget("curve.info_toggle"):expect({ present = false })

local meurthe = eguidev.widget("pane.atlas.curve.meurthe")
meurthe:scroll_into_view()
meurthe:click()
eguidev.widget("app.curve.name"):expect({ label = "Meurthe" })
eguidev.widget("curve.info_pane"):expect({ present = false })
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ visible = true })
eguidev.widget("curve.info_toggle"):click()
eguidev.widget("curve.info_pane"):expect({ present = false })
