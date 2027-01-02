<?php

declare(strict_types=1);

/**
 * @param list<int> $any
 * @param array{0: string, 1?: string} $one_or_two
 */
function zip_arrays_of_known_sizes(array $any, array $one_or_two): void
{
    \Mago\confirm(array_map(null, [1, 2], ['a']), "non-empty-list<list{int(1)|int(2), null|string('a')}>");
    \Mago\confirm(array_map(null, [1, 2], []), 'non-empty-list<list{int(1)|int(2), null}>');
    \Mago\confirm(array_map(null, [1, 2], ['a', 'b']), "non-empty-list<list{int(1)|int(2), string('a')|string('b')}>");
    \Mago\confirm(array_map(null, [1, 2], $one_or_two), 'non-empty-list<list{int(1)|int(2), null|string}>');
    \Mago\confirm(array_map(null, [1], $one_or_two), 'non-empty-list<list{int(1)|null, string}>');
    \Mago\confirm(array_map(null, [1, 2], $any), 'non-empty-list<list{int(1)|int(2)|null, int|null}>');
    \Mago\confirm(array_map(null, $any, $any), 'list<list{int, int}>');
}
