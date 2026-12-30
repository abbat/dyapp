import SwiftUI

func networkResumePhase(_ phase: ScenePhase) -> Bool { phase == .active }

func resumeNetworkSelectionOnActive() {
    Task.detached { try? resumeNetworkSelection() }
}
