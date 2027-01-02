<?php

declare(strict_types=1);

/** @param static-closure(int): int $callback */
function takes_a_static_closure(Closure $callback): void
{
    $callback(1);
}

final class MakesStaticClosures
{
    /** @return static-closure(): int */
    public function make(): Closure
    {
        return static fn(): int => 1;
    }

    /** @return static-closure(): int */
    public function make_bound(): Closure
    {
        // @mago-expect analysis:invalid-return-statement
        return fn(): int => 1;
    }
}

\Mago\confirm(static fn(int $number): int => $number, '(static-closure(int): int)');
\Mago\confirm(static function (int $number): int {
    return $number;
}, '(static-closure(int): int)');
\Mago\confirm(fn(int $number): int => $number, '(closure(int): int)');
\Mago\confirm(strlen(...), '(pure-closure(string): non-negative-int)');

takes_a_static_closure(static fn(int $number): int => $number);
