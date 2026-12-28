import unittest

import apple_simulator_bundle as SIMULATOR


class GeometryTests(unittest.TestCase):
    def test_localized_geometry_allows_one_ulp_of_native_rounding(
        self,
    ) -> None:
        visible = (
            b"element=(0, 97.66666666666666, 20, 20) "
            b"viewport=(0, 97.66666666666667, 20, 20) "
            b"locale=en_US actualTextSize=accessibility-medium"
        )
        self.assertTrue(SIMULATOR.localized_geometry(visible, "en_US"))
        visible = (
            b"element=(0, 0, 20, 757.6666666666667) "
            b"viewport=(0, 0, 20, 757.6666666666666) "
            b"locale=en_US actualTextSize=accessibility-medium"
        )
        self.assertTrue(SIMULATOR.localized_geometry(visible, "en_US"))
        independent_sum = (
            b"element=(16.0, 466.00000000000006, 361.0, 135.66666666666669) "
            b"viewport=(16.0, 203.33333333333331, 361.0, 398.3333333333333) "
            b"locale=ru_RU actualTextSize=accessibility-medium"
        )
        self.assertTrue(SIMULATOR.localized_geometry(independent_sum, "ru_RU"))
        outside = visible.replace(b"757.6666666666667", b"757.6667")
        self.assertFalse(SIMULATOR.localized_geometry(outside, "en_US"))
