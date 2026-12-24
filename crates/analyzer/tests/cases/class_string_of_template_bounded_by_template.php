<?php

declare(strict_types=1);

class ClassStringBoundAnimal
{
}

final class ClassStringBoundDog extends ClassStringBoundAnimal
{
}

final class ClassStringBoundCat extends ClassStringBoundAnimal
{
}

final class ClassStringBoundFish extends ClassStringBoundAnimal
{
}

/**
 * @template T of ClassStringBoundAnimal
 */
interface ClassStringBoundShelter
{
    /**
     * @template C of T
     *
     * @param class-string<C> $class
     *
     * @return C
     */
    public function adopt(string $class): ClassStringBoundAnimal;
}

/**
 * @param ClassStringBoundShelter<ClassStringBoundDog> $shelter
 */
function class_string_bound_adopt_dog(ClassStringBoundShelter $shelter): ClassStringBoundDog
{
    return $shelter->adopt(ClassStringBoundDog::class);
}

/**
 * @param ClassStringBoundShelter<ClassStringBoundDog|ClassStringBoundCat> $shelter
 */
function class_string_bound_adopt_one_of_two(ClassStringBoundShelter $shelter): ClassStringBoundDog
{
    return $shelter->adopt(ClassStringBoundDog::class);
}

/**
 * @param ClassStringBoundShelter<ClassStringBoundDog> $shelter
 */
function class_string_bound_adopt_fish(ClassStringBoundShelter $shelter): ClassStringBoundAnimal
{
    // @mago-expect analysis:invalid-argument
    return $shelter->adopt(ClassStringBoundFish::class);
}
