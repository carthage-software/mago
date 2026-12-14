<?php

declare(strict_types=1);

/**
 * @psalm-type A = B
 * @psalm-type B = A
 */
final class TypeAliasCycle
{
    /** @param A $value */
    public function take(mixed $value): void
    {
    }
}

/**
 * @psalm-type A = B|int
 * @psalm-type B = A|string
 */
final class TypeAliasCycleWithMembers
{
    /** @param A $value */
    public function take(mixed $value): void
    {
    }
}

(new TypeAliasCycle())->take(1);

$holder = new TypeAliasCycleWithMembers();
$holder->take(1);
$holder->take('x');
