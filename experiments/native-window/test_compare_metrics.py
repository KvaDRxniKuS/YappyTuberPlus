import io
import unittest
from compare_metrics import FIELDS, summarize

HEADER = ",".join(FIELDS) + "\n"
class MetricsTests(unittest.TestCase):
    def test_per_window_unmatched_and_intervals_not_frames(self):
        text = HEADER + "1.0,9,60,1,2,0\n1.1,7,30,3,4,1\n2.0,9,50,2,5,2\n"
        report = summarize(io.StringIO(text))
        self.assertEqual(set(report), {"7", "9"})
        self.assertEqual(report["9"]["summary_rows"], 2)
        self.assertEqual(report["9"]["present_calls_per_second_p50_of_rows"], 50)
        self.assertEqual(report["9"]["draw_wall_max_ms_p95_of_rows"], 5)
        self.assertEqual(report["7"]["acquire_retries_total"], 1)
    def test_invalid_and_nonmonotonic(self):
        for bad in ("oops\n", HEADER+"1,1,nan,1,2,0\n", HEADER+"1,1,1,3,2,0\n", HEADER+"2,1,1,1,1,0\n1,1,1,1,1,0\n", HEADER+"1,1,1,1,1,0,extra\n"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                summarize(io.StringIO(bad))
    def test_empty_is_not_zero_measurement(self):
        self.assertEqual(summarize(io.StringIO(HEADER)), {})

if __name__ == "__main__":
    unittest.main()
