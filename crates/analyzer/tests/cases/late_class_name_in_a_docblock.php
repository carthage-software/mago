<?php

declare(strict_types=1);

class LateClassName
{
    /** @return static::class */
    public function name(): string
    {
        return static::class;
    }

    /** @param static::class $name */
    public function take(string $name): void
    {
        echo $name;
    }
}

final class LateClassNameChild extends LateClassName {}

/** @return class-string<LateClassName> */
function late_class_name(LateClassName $object): string
{
    $object->take($object::class);

    return $object->name();
}

/** @return 'LateClassNameChild' */
function late_class_name_of_final(LateClassNameChild $object): string
{
    return $object->name();
}

echo late_class_name(new LateClassNameChild());
echo late_class_name_of_final(new LateClassNameChild());
