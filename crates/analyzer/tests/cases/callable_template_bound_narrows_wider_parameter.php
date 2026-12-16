<?php

declare(strict_types=1);

/**
 * @template T
 */
interface BoundComparable
{
    /**
     * @param T $other
     */
    public function compare(mixed $other): int;
}

/**
 * @implements BoundComparable<BoundVersion>
 */
final class BoundVersion implements BoundComparable
{
    public function compare(mixed $other): int
    {
        return 0;
    }
}

/**
 * @implements BoundComparable<BoundBuild>
 */
final class BoundBuild implements BoundComparable
{
    public function compare(mixed $other): int
    {
        return 0;
    }
}

/**
 * @template T of BoundComparable<T>
 *
 * @param callable(T): void $callback
 *
 * @return T
 *
 * @throws LogicException
 */
function bound_self(callable $callback): BoundComparable
{
    throw new LogicException();
}

/**
 * @template T of BoundComparable
 *
 * @param callable(T): void $callback
 *
 * @return T
 *
 * @throws LogicException
 */
function bound_plain(callable $callback): BoundComparable
{
    throw new LogicException();
}

function bound_takes_version(BoundVersion $version): void
{
    echo $version->compare($version);
}

/**
 * @throws LogicException
 */
function bound_calls(): void
{
    bound_takes_version(bound_self(function (?BoundVersion $version): void {}));
    bound_takes_version(bound_self(function (BoundVersion|string $version): void {}));
    bound_takes_version(bound_plain(function (?BoundVersion $version): void {}));
}

/**
 * @throws LogicException
 *
 * @return BoundBuild|BoundVersion
 */
function bound_many(): BoundComparable
{
    return bound_self(function (BoundVersion|BoundBuild|null $comparable): void {});
}
