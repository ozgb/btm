	.globaltype __stack_pointer, i32
	.globl spike_get_sp
	.type spike_get_sp,@function
spike_get_sp:
	.functype spike_get_sp () -> (i32)
	global.get __stack_pointer
	end_function
	.globl spike_set_sp
	.type spike_set_sp,@function
spike_set_sp:
	.functype spike_set_sp (i32) -> ()
	local.get 0
	global.set __stack_pointer
	end_function
