import { describe, expect, it } from 'vite-plus/test';

import { toBuyFirst } from './sort';

describe('toBuyFirst', () => {
    it('puts items to buy before bought ones, each alphabetical ignoring case', () => {
        const items = [
            { name: 'eggs', purchased: true },
            { name: 'Milk', purchased: false },
            { name: 'Apples', purchased: true },
            { name: 'bread', purchased: false },
        ];

        expect(items.sort(toBuyFirst).map((item) => item.name)).toEqual(['bread', 'Milk', 'Apples', 'eggs']);
    });
});
