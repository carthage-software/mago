<?php

declare(strict_types=1);

/** @enum-interface */
interface OpenTemplateLabel extends UnitEnum
{
}

final class OpenTemplateMagic
{
    public function __get(string $name): int
    {
        return strlen($name);
    }
}

/**
 * @template T of object
 *
 * @param OpenTemplateLabel&T $label
 */
function property_of_an_intersection_with_an_open_template(object $label): mixed
{
    // @mago-expect analysis:ambiguous-object-property-access
    return $label->anything;
}

/**
 * @template T of object
 *
 * @param OpenTemplateMagic&T $magic
 */
function magic_property_of_an_intersection_with_an_open_template(object $magic): int
{
    return $magic->anything;
}
