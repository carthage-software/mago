<?php

declare(strict_types=1);

class UnsetReadonlyThroughTemplate
{
    public function __construct(
        public readonly int $value = 0,
    ) {}
}

/**
 * @template T of UnsetReadonlyThroughTemplate
 *
 * @param T $object
 */
function unset_readonly_property_through_template(UnsetReadonlyThroughTemplate $object): int
{
    $old = $object->value;
    // @mago-expect analysis:invalid-unset
    unset($object->value);

    return $old;
}
