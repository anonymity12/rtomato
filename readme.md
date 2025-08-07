# Tomato Timer with Rust and Redis


![alt text](imgs/readme/image.png)

## saved to local file:

pomodoro_data.json
pomodoro_settings.json

## ALSO! saved to remote redis server:

(note: you must have redis server running, and provide REDIS_URL in .env file)


localhost:6379> get pomodoro:settings
"{\"work_duration\":25,\"break_duration\":5,\"long_break_duration\":15,\"sessions_until_long_break\":4,\"timezone_offset\":28800}"
localhost:6379> get pomodoro:data
"{\"total_sessions\":5,\"today_sessions\":1,\"last_updated\":\"2025-08-05\"}"
localhost:6379>


===

tutor:
https://ratatui.rs/tutorials/json-editor/closing-thoughts/


# 用rust 写一个 命令行的 tomato timer


1 ) 


main.rs:


初始化 terminal

初始化 应用状态

把 状态（model/app） 和 terminal （view） 绑定

这个绑定 是指 弄一个 无尽的loop

loop 里面 是 terminal 不断 按照 ui.rs 里面 的逻辑 ，渲染 应用状态 （model/app）


2 )  

app.rs


应用的状态也

实际上 是一个 struct 

以及操作 struct 里面的 各种  field  的 函数

比如

- save_key_value() 保存数据到自己的 key_input, value_input field
- toggle_editing() 修改应用当前的编辑状态，到底是在编辑 key, 还是 value
- print_json() ，打印 内部的 kv 到 终端



3  ） 

ui.rs

这是 使用 ratatui 的 核心 逻辑

逻辑是：

- 使用 Layout 对象，使用 split 方法   对屏幕（Frame对象）进行规划，拆分
- 然后使用 Frame 对象的 render_widget () 来 写入真正要展示的数据。
- 回到main.rs 你会注意到： run_app() 函数里面 的无尽循环，就干了两件事：
    - 让 terminal 绘制 （draw方法） Frame对象
    - 根据 keyEvent 更新 应用状态（model/app）