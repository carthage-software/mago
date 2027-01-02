<?php

declare(strict_types=1);

class OpenShape
{
    public function run(): int
    {
        return 1;
    }
}

final class OpenShapeWithName extends OpenShape implements Countable
{
    public string $name = 'x';

    public function count(): int
    {
        return 3;
    }
}

final class ClosedShape
{
    public int $id = 1;
}

/**
 * @psalm-assert-if-true object{name: string} $value
 */
function has_name(object $value): bool
{
    return isset($value->name) && is_string($value->name);
}

/**
 * @param object{name: string} $value
 */
function count_shape(object $value): int
{
    return $value instanceof Countable ? count($value) : 0;
}

/**
 * @param object{name: string} $value
 */
function run_shape(object $value): int
{
    return $value instanceof OpenShape ? $value->run() : 0;
}

function name_of_open_class(OpenShape $value): string
{
    return has_name($value) ? $value->name : 'none';
}

function name_of_closed_class(ClosedShape $value): int
{
    // @mago-expect analysis:impossible-type-comparison
    return has_name($value) ? 0 : $value->id;
}

echo count_shape(new OpenShapeWithName()), ' ', run_shape(new OpenShapeWithName()), ' ';
echo name_of_open_class(new OpenShapeWithName()), ' ', name_of_open_class(new OpenShape()), ' ';
echo name_of_closed_class(new ClosedShape()), "\n";
