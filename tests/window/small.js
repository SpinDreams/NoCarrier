// 760x520
await packets(2);
await area('General chat'); await row('What are you all reading');
check('nothing sticks out', document.documentElement.scrollWidth <= innerWidth);
await done();
