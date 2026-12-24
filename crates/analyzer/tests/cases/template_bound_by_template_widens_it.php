<?php

declare(strict_types=1);

/**
 * @template T
 */
interface WidenCollection
{
    /**
     * @return T
     */
    public function first(): mixed;
}

/**
 * @template PK of positive-int|non-empty-string
 */
abstract class WidenEntity
{
    /** @var PK|null */
    public mixed $key = null;
}

/**
 * @extends WidenEntity<positive-int>
 */
final class WidenProduct extends WidenEntity
{
}

/**
 * @extends WidenEntity<non-empty-string>
 */
final class WidenTag extends WidenEntity
{
}

/**
 * @template PK of positive-int|non-empty-string
 * @template E of WidenEntity<PK>
 *
 * @param PK $key
 * @param WidenCollection<E> $entities
 *
 * @return E
 */
function widen_pick(int|string $key, WidenCollection $entities): WidenEntity
{
    echo $key;

    return $entities->first();
}

/**
 * @template T
 * @template U of T
 *
 * @param T $first
 * @param U $second
 *
 * @return U
 */
function widen_second(mixed $first, mixed $second): mixed
{
    echo gettype($first);

    return $second;
}

/**
 * @template T of int
 * @template U of T
 *
 * @param T $first
 * @param U $second
 *
 * @return U
 */
function widen_second_int(mixed $first, mixed $second): int
{
    echo $first;

    return $second;
}

/**
 * @param WidenCollection<WidenProduct> $products
 * @param WidenCollection<WidenTag> $tags
 */
function widen_calls(WidenCollection $products, WidenCollection $tags): void
{
    widen_pick(1, $products);
    // @mago-expect analysis:template-constraint-violation
    widen_pick(1, $tags);
    // @mago-expect analysis:template-constraint-violation
    widen_pick('a', $products);
}

/**
 * @return 2
 */
function widen_second_literal(): int
{
    return widen_second(1, 2);
}

function widen_second_other_type(): void
{
    // @mago-expect analysis:template-constraint-violation,invalid-argument
    widen_second(1, 'x');
}

function widen_second_int_calls(): int
{
    return widen_second_int(1, 2);
}

function widen_second_int_outside_bound(): void
{
    // @mago-expect analysis:template-constraint-violation,invalid-argument
    widen_second_int(1, 'x');
}
