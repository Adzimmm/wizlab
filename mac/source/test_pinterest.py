import unittest
from unittest.mock import patch
from urllib.request import Request
import downloader as worker

class PinterestTests(unittest.TestCase):
    def test_pin_links(self):
        for link in ['https://www.pinterest.com/pin/123456/', 'https://pinterest.com/pin/title--123456/?share=1', 'https://uk.pinterest.com/pin/123456/']:
            self.assertTrue(worker.valid_url(link))
            self.assertEqual(worker.pinterest_pin(link), 'https://www.pinterest.com/pin/123456/')
        self.assertEqual(worker.normalize_url('Look at this! https://pin.it/abc123'), 'https://pin.it/abc123')
    def test_wrong_links(self):
        for link in ['https://pinterest.com.evil.test/pin/123/', 'https://user@pinterest.com/pin/123/', 'http://pin.it/test', 'https://evil.test/pin.it/test']:
            self.assertFalse(worker.valid_url(link))
        for link in ['https://pinterest.com/user/board/', 'https://pinterest.com/', 'https://pinterest.com/pin/not-a-number/']:
            with self.assertRaises(ValueError): worker.pinterest_pin(link)
    def test_short_link_resolution(self):
        class Response:
            url = 'https://www.pinterest.com/pin/123456/?sent=true'
            def __enter__(self): return self
            def __exit__(self, *args): pass
        with patch.object(worker, 'build_opener') as opener:
            opener.return_value.open.return_value = Response()
            self.assertEqual(worker.pinterest_pin('https://pin.it/abc'), 'https://www.pinterest.com/pin/123456/')
            handler = opener.call_args.args[0]
            with self.assertRaises(ValueError):
                handler.redirect_request(Request('https://pin.it/abc'), None, 302, '', {}, 'https://evil.test/')
    def test_platform_errors(self):
        self.assertNotIn('TikTok', worker.friendly_error('403 Forbidden'))
        self.assertIn('Image-only', worker.friendly_error('No video formats found'))

if __name__ == '__main__': unittest.main()
