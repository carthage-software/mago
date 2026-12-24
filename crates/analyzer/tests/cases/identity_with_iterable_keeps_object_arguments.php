<?php

declare(strict_types=1);

interface Animal
{
}

interface Pet
{
}

/**
 * @param iterable<Animal> $animals
 * @param ArrayObject<int, Pet> $pets
 *
 * @return ArrayObject<int, Pet>
 */
function same_pets(iterable $animals, ArrayObject $pets): ArrayObject
{
    if ($animals === $pets) {
        return $animals;
    }

    return $pets;
}
