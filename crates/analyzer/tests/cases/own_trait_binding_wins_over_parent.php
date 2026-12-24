<?php

declare(strict_types=1);

/**
 * @template T of object
 */
trait OwnBindingFactory
{
    /**
     * @return T
     *
     * @throws RuntimeException
     */
    public static function factory(): object
    {
        throw new RuntimeException('unreachable');
    }
}

class OwnBindingAnimalFactory
{
    public function animalOnly(): void {}
}

class OwnBindingDogFactory
{
    public function trained(): void {}
}

class OwnBindingAnimal
{
    /** @use OwnBindingFactory<OwnBindingAnimalFactory> */
    use OwnBindingFactory;
}

// @mago-expect analysis:invalid-template-parameter
class OwnBindingDog extends OwnBindingAnimal
{
    /** @use OwnBindingFactory<OwnBindingDogFactory> */
    use OwnBindingFactory;
}

class OwnBindingCat extends OwnBindingAnimal {}

/**
 * @throws RuntimeException
 */
function own_binding_factories(): void
{
    OwnBindingDog::factory()->trained();
    OwnBindingAnimal::factory()->animalOnly();
    OwnBindingCat::factory()->animalOnly();
}
