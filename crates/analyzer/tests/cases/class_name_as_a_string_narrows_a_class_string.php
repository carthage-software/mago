<?php

declare(strict_types=1);

final class NamedKnown {}

final class NamedOther {}

function named_match(NamedKnown|NamedOther $object): int
{
    $name = $object::class;

    return match ($name) {
        'NamedKnown' => 1,
        'NamedOther' => 2,
    };
}

/** @param class-string<NamedKnown>|class-string<NamedOther> $name */
function named_match_of_final_classes(string $name): int
{
    return match ($name) {
        'NamedKnown' => 1,
        'NamedOther' => 2,
    };
}

function named_get_class(NamedKnown|NamedOther $object): int
{
    return match (get_class($object)) {
        'NamedKnown' => 1,
        'NamedOther' => 2,
    };
}

function named_get_class_switch(NamedKnown|NamedOther $object): int
{
    switch (get_class($object)) {
        case 'NamedKnown':
            return 1;
        case 'NamedOther':
            return 2;
    }
}

/** @return 'NamedOther' */
function named_if(NamedKnown|NamedOther $object): string
{
    $name = $object::class;
    if ($name === 'NamedKnown') {
        return NamedOther::class;
    }

    return $name;
}

function named_in_another_case(NamedKnown|NamedOther $object): int
{
    $name = $object::class;

    // @mago-expect analysis:match-not-exhaustive,unhandled-thrown-type
    return match ($name) {
        'namedknown' => 1,
        'NamedOther' => 2,
    };
}
