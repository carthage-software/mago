<?php

declare(strict_types=1);

final class StaticPropertyShapeHolder
{
    public static string $id = 'a';
}

final class InstancePropertyShapeHolder
{
    public string $id = 'a';
}

/** @param object{id: string, ...} $object */
function static_property_shape_takes(object $object): string
{
    return $object->id;
}

static_property_shape_takes(new StaticPropertyShapeHolder());
static_property_shape_takes(new InstancePropertyShapeHolder());
