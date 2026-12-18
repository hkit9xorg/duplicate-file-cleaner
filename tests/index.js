'use strict';
/* Entry point so `node --test tests/` works on Node 24
   (a bare directory argument is loaded as a module). */
require('./format.test.js');
require('./selection.test.js');
require('./virtual-list.test.js');
require('./tools.test.js');
