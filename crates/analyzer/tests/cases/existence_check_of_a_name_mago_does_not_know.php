<?php

declare(strict_types=1);

final class GuardedKnown {}

/** @param class-string $class */
function guarded_take_class(string $class): string
{
    return $class;
}

/** @param class-string<Countable> $class */
function guarded_take_countable(string $class): string
{
    return $class;
}

function guarded_class(): string
{
    $class = 'Vendor\\Optional\\Dumper';
    if (!class_exists($class)) {
        return 'none';
    }

    return guarded_take_class($class);
}

/** @return list<class-string> */
function guarded_interfaces(): array
{
    $found = [];
    foreach (['Vendor\\Optional\\A', 'Vendor\\Optional\\B'] as $name) {
        if (interface_exists($name)) {
            $found[] = $name;
        }
    }

    return $found;
}

function guarded_method(): bool
{
    $class = 'Vendor\\Optional\\Dumper';

    return class_exists($class) && method_exists($class, 'dump');
}

function guarded_subclass(): string
{
    $class = 'Vendor\\Optional\\Dumper';

    return is_subclass_of($class, Countable::class) ? guarded_take_countable($class) : '';
}

function guarded_function(): mixed
{
    $name = 'vendor_optional_function';

    return function_exists($name) ? $name() : null;
}

function guarded_callable(): mixed
{
    $name = 'Vendor\\Optional\\Dumper::dump';

    return is_callable($name) ? $name() : null;
}

function guarded_not_a_name(): string
{
    $name = 'not a class';

    return class_exists($name) ? strtoupper($name) : ''; // @mago-expect analysis:impossible-type-comparison,no-value
}

function guarded_class_is_no_interface(): string
{
    $name = 'GuardedKnown';

    return interface_exists($name) ? strtoupper($name) : ''; // @mago-expect analysis:no-value
}
