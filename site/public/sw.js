self.addEventListener('install',event=>event.waitUntil(caches.open('dq-1').then(cache=>cache.addAll(['/offline.html','/brand/mark.svg']))))
self.addEventListener('fetch',event=>{if(event.request.mode==='navigate'&&event.request.method==='GET')event.respondWith(fetch(event.request).catch(()=>caches.match('/offline.html')))})
