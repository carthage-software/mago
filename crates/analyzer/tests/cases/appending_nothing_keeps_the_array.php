<?php

declare(strict_types=1);

function append_nothing(): void
{
    $array = [];
    array_push($array, ...[]);
    \Mago\confirm($array, 'array{}');
    array_unshift($array, ...[]);
    \Mago\confirm($array, 'array{}');
    array_push($array);
    \Mago\confirm($array, 'array{}');

    $shape = ['a' => 1];
    array_push($shape, ...[]);
    \Mago\confirm($shape, "array{'a': int(1)}");

    $sparse = [3 => 'a'];
    array_push($sparse, ...[]);
    \Mago\confirm($sparse, "array{3: string('a')}");
    array_unshift($sparse, ...[]);
    \Mago\confirm($sparse, "non-empty-list<string('a')>");

    $list = [1];
    array_push($list, ...[], ...[2]);
    \Mago\confirm($list, 'non-empty-list<int(1)|int(2)>');
}
