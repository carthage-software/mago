<?php

declare(strict_types=1);

/** @param class-string<Closure> $class */
function class_string_of_closure_takes(string $class): string
{
    return $class;
}

/** @return class-string<Closure> */
function class_string_of_closure_gives(): string
{
    return Closure::class;
}

class_string_of_closure_takes(class_string_of_closure_gives());
class_string_of_closure_takes(Closure::class);
class_string_of_closure_takes(stdClass::class);
