<?php

declare(strict_types=1);

final class CoalesceAfterEitherIsSet
{
    public string $city = '';
}

function coalesce_after_either_is_truthy(?CoalesceAfterEitherIsSet $billing, ?CoalesceAfterEitherIsSet $delivery): string
{
    if ($billing || $delivery) {
        return ($delivery ?? $billing)->city;
    }

    return '';
}

function coalesce_after_either_is_string(?string $first, ?string $second): string
{
    if (is_string($first) || is_string($second)) {
        return $second ?? $first;
    }

    return '';
}

/**
 * @param array{billing: ?CoalesceAfterEitherIsSet, delivery: ?CoalesceAfterEitherIsSet} $addresses
 */
function coalesce_after_either_item_is_not_null(array $addresses): string
{
    if ($addresses['billing'] !== null || $addresses['delivery'] !== null) {
        return ($addresses['delivery'] ?? $addresses['billing'])->city;
    }

    return '';
}

function coalesce_after_unrelated_flag_may_be_null(?CoalesceAfterEitherIsSet $billing, ?CoalesceAfterEitherIsSet $delivery, bool $flag): string
{
    if ($billing || $flag) {
        // @mago-expect analysis:possibly-null-property-access,nullable-return-statement,invalid-return-statement
        return ($delivery ?? $billing)->city;
    }

    return '';
}
