"Logical processes and their execution context (spec §5, §6.3–6.4, §8.11.7, §28.1): Process,
the ProcessorScheduler behind the global Processor, logical Contexts, dynamic bindings and
process-local facilities. Stage 1 has one process and no suspend/resume protocol."
Package { #name : #'Kernel-Processes', #requires : [ #'Kernel-Collections' ], #globals : { #Processor : #ProcessorScheduler } }
