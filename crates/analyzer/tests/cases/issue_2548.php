<?php

declare(strict_types=1);

namespace Issue2548;

final class User
{
    public function getName(): string
    {
        return 'foo';
    }
}

/**
 * @param list<int> $numbers
 */
function pipe_into_closures(User $user, array $numbers, int $count): void
{
    \Mago\confirm($user |> (static fn($u) => $u->getName()), 'string');
    \Mago\confirm(
        $user |> (static fn($u) => $u->getName()) |> (static function ($name) {
            return [$name];
        }),
        'list{string}',
    );
    \Mago\confirm($numbers |> (static fn($all) => array_map(static fn($n) => $n * 2, $all)), 'list<int>');

    $user |> (static fn(string $u) => $u); // @mago-expect analysis:invalid-argument

    $before = $count;
    $count++ |> (static fn($c) => $c);
    \Mago\confirm($before, 'int');

    $sum = 0;
    foreach ($numbers as $number) {
        $sum = $sum |> (static fn($total) => $total + $number);
    }

    \Mago\confirm($sum, 'int');
}
