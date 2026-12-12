'use strict';

function createEventHub() {
  const clients = new Set();

  function attach(req, res, initialPayload) {
    res.writeHead(200, {
      'Content-Type': 'text/event-stream',
      'Cache-Control': 'no-cache',
      'Connection': 'keep-alive',
    });
    if (initialPayload) {
      res.write(`data: ${JSON.stringify(initialPayload)}\n\n`);
    }
    clients.add(res);
    res.on('close', () => clients.delete(res));
  }

  function broadcast(payload) {
    const msg = `data: ${JSON.stringify(payload)}\n\n`;
    for (const res of clients) {
      try { res.write(msg); }
      catch { clients.delete(res); }
    }
  }

  return { attach, broadcast };
}

module.exports = { createEventHub };
