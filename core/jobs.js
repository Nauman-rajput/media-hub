'use strict';

function createJobLimiter({ getMax }) {
  let activeStreams = 0;
  let activeDownloads = 0;

  function acquireStream() {
    const maxTotal = getMax().total;
    const maxStreams = getMax().streams;
    if (activeStreams >= maxStreams || (activeStreams + activeDownloads) >= maxTotal) return false;
    activeStreams++;
    return true;
  }

  function releaseStream() {
    activeStreams = Math.max(0, activeStreams - 1);
  }

  function setActiveDownloads(count) {
    activeDownloads = Math.max(0, Number(count) || 0);
  }

  function stats() {
    const m = getMax();
    return {
      activeStreams,
      maxStreams: m.streams,
      activeDownloads,
      maxDownloads: m.downloads,
      maxTotal: m.total,
    };
  }

  return { acquireStream, releaseStream, setActiveDownloads, stats };
}

module.exports = { createJobLimiter };
