# ClipDrop Protocol v1

Simple, local-first protocol for streaming game clips and screenshots from a desktop computer to an Android device over LAN or VPN.

## Discovery (UDP)

- **Port:** `48766`
- Desktop periodically broadcasts (or on demand sends):
  ```json
  { "type": "clipdrop_discover", "version": 1 }
  ```
- Android listener replies directly to the sender's UDP address with:
  ```json
  {
    "type": "clipdrop_device",
    "version": 1,
    "name": "My Phone",
    "port": 48765,
    "device_id": "uuid-string"
  }
  ```

## HTTP API (Android Receiver)

Default port: `48765` (configurable).

### `GET /api/v1/ping`
Health check and device info. Requires no auth so desktop can show device online status.

Response `200 OK`:
```json
{
  "app": "ClipDrop",
  "version": 1,
  "name": "My Phone",
  "device_id": "uuid-string"
}
```

### `POST /api/v1/upload`
Streams a raw file body directly into Android `MediaStore` under `DCIM/ClipDrop`.

Required headers:
- `X-ClipDrop-Pin: <6-digit pin>`
- `X-ClipDrop-Filename: <url-encoded original filename>`
- `Content-Type: <mime type, e.g. video/mp4 or image/png>`
- `Content-Length: <exact byte length>`

Responses:
- `200 OK`:
  ```json
  { "ok": true, "filename": "clip.mp4", "bytes": 12345678 }
  ```
- `401 Unauthorized`: invalid or missing PIN
- `400 Bad Request`: missing headers or unsupported file type
- `500 Internal Server Error`: storage failure

## Supported Media Types

- Video: `.mp4`, `.mov`, `.mkv`, `.webm`
- Images: `.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`
