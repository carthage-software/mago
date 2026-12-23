<?php

declare(strict_types=1);

final class ObjectShapeAssertionWider
{
    public int|string $id = 1;
}

final class ObjectShapeAssertionMagic
{
    public function __get(string $name): mixed
    {
        return $name;
    }
}

final class ObjectShapeAssertionNoId
{
    public string $name = '';
}

enum ObjectShapeAssertionSuit: string
{
    case Hearts = 'h';
}

/**
 * @psalm-assert-if-true object{id: int} $value
 */
function object_shape_assertion_has_id(mixed $value): bool
{
    return is_object($value) && isset($value->id) && is_int($value->id);
}

/**
 * @psalm-assert-if-true object{value: string} $value
 */
function object_shape_assertion_has_value(mixed $value): bool
{
    return is_object($value) && isset($value->value) && is_string($value->value);
}

function object_shape_assertion_on_final_class_and_enum(
    ObjectShapeAssertionWider $wider,
    ObjectShapeAssertionMagic $magic,
    ObjectShapeAssertionSuit $suit,
    ObjectShapeAssertionNoId $no_id,
): int {
    $total = 0;
    if (object_shape_assertion_has_id($wider)) {
        $total++;
    }

    if (object_shape_assertion_has_id($magic)) {
        $total++;
    }

    if (object_shape_assertion_has_value($suit)) {
        $total += strlen($suit->value);
    }

    // @mago-expect analysis:impossible-type-comparison
    if (object_shape_assertion_has_id($no_id)) {
        $total++;
    }

    return $total;
}
