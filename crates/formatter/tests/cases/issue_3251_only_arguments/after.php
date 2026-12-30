<?php

$message = sprintf(
    'The option "%s" with the value "%s" is not one of the allowed values in this configuration.',
    $option,
    $value,
);

$list = [
    'The first long value of the list that does not fit on one line together',
    'The second long value of the list'
];

$object = new SomeVeryLongClassNameForTheTest(
    'The first long argument of the constructor that breaks',
    'The second long argument of the constructor',
);

$object?->method(
    'The first long argument of the method call that breaks',
    'The second long argument of the method call that breaks',
);

function with_many_parameters(
    string $firstVeryLongParameterName,
    string $secondVeryLongParameterName,
    string $thirdVeryLongParameterName
): void {}

$set = isset(
    $firstLongVariableName['with a long key'],
    $secondLongVariableName['with a long key'],
    $thirdLongVariableName['with a long key'],
);

unset(
    $firstLongVariableName['with a long key'],
    $secondLongVariableName['with a long key'],
    $thirdLongVariableName['with a long key'],
);

$value = match ($message) {
    'a', 'b' => 1,
    default => 2
};
