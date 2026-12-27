// The one order's rules given to the page's lists (lib/wasm/order), as a page has them a few ms after it starts.
import { rulesWasm } from './rulesWasm.ts';

const { giveOrderRules } = await import('../../src/lib/wasm/order.ts');
giveOrderRules((await rulesWasm()) as never);
