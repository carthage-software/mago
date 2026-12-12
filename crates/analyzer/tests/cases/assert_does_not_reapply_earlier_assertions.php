<?php

declare(strict_types=1);

abstract class StaleAssertMeta
{
}

final class StaleAssertA extends StaleAssertMeta
{
}

final class StaleAssertB extends StaleAssertMeta
{
}

final class StaleAssertC extends StaleAssertMeta
{
}

/**
 * @psalm-assert-if-true StaleAssertA $meta
 */
function stale_assert_is_a(StaleAssertMeta $meta): bool
{
    return $meta instanceof StaleAssertA;
}

/**
 * @psalm-assert-if-true StaleAssertB $meta
 */
function stale_assert_is_b(StaleAssertMeta $meta): bool
{
    return $meta instanceof StaleAssertB;
}

/**
 * @psalm-assert-if-true StaleAssertC $meta
 */
function stale_assert_is_c(StaleAssertMeta $meta): bool
{
    return $meta instanceof StaleAssertC;
}

/**
 * @param list<StaleAssertMeta> $all
 */
function stale_assert_branches(array $all): void
{
    foreach ($all as $meta) {
        if (!stale_assert_is_a($meta) && !stale_assert_is_b($meta) && !stale_assert_is_c($meta)) {
            continue;
        }

        // @mago-expect analysis:redundant-logical-operation,redundant-type-comparison
        assert($meta instanceof StaleAssertA || $meta instanceof StaleAssertB || $meta instanceof StaleAssertC);

        if (stale_assert_is_a($meta) || stale_assert_is_b($meta)) {
            echo 'a or b';
        // @mago-expect analysis:redundant-type-comparison
        } elseif (stale_assert_is_c($meta)) {
            assert($meta instanceof StaleAssertC);
        }
    }
}
